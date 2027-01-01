use laravel::validation::{Field, RuleError, ValidationRule};

/// An address part such as `jurnal-pendidikan`.
pub struct Slug;

impl ValidationRule for Slug {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(value) if is_slug(value) => Ok(()),
            _ => Err(field.reject("Use only small letters, numbers, and single hyphens between them.")),
        }
    }
}

/// An ISSN such as `2049-3630`, whose last character checks the others.
pub struct Issn;

impl ValidationRule for Issn {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(value) if is_issn(value) => Ok(()),
            _ => Err(field.reject("This is not a valid ISSN. Check the number, for example 2049-3630.")),
        }
    }
}

fn is_slug(value: &str) -> bool {
    value
        .split('-')
        .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

fn is_issn(value: &str) -> bool {
    let Some((start, end)) = value.split_once('-') else {
        return false;
    };
    if start.len() != 4 || end.len() != 4 {
        return false;
    }

    let mut sum = 0;
    for (index, character) in start.chars().chain(end.chars()).enumerate() {
        let digit = match character {
            'X' if index == 7 => 10,
            _ => match character.to_digit(10) {
                Some(digit) => digit,
                None => return false,
            },
        };
        sum += digit * (8 - index as u32);
    }

    sum % 11 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issn_check_digits_are_verified() {
        for valid in ["2049-3630", "0317-8471", "2434-561X"] {
            assert!(is_issn(valid), "{valid}");
        }
        for invalid in [
            "2049-3631",
            "20493630",
            "2049-363X",
            "X049-3630",
            "2049-36300",
            "",
            "é49-3630",
        ] {
            assert!(!is_issn(invalid), "{invalid}");
        }
    }

    #[test]
    fn slugs_are_safe_in_an_address() {
        for valid in ["jurnal", "jurnal-2", "a-b-c"] {
            assert!(is_slug(valid), "{valid}");
        }
        for invalid in ["", "-a", "a-", "a--b", "A", "a b", "a/b", "é", "a_b"] {
            assert!(!is_slug(invalid), "{invalid}");
        }
    }
}
