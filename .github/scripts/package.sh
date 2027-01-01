#!/usr/bin/env bash
# Helpers that the CI jobs share to try out a package.
set -euo pipefail

home="$RUNNER_TEMP/Jurnal Ünïcode 日本"

sql() {
    local password port
    password=$(sed -n 's/^database_password = "\(.*\)"$/\1/p' "$DATA/data/config/secrets.toml")
    port=$(awk '/^\[database\]/ { db = 1 } db && /^port/ { print $3; exit }' "$DATA/data/config/journaldock.toml")
    MYSQL_PWD=$password "$DATA/mysql/bin/mysql" --default-character-set=utf8mb4 -N \
        -h127.0.0.1 -P"$port" -ujournaldock journaldock "$@" | tr -d '\r'
}

case "$1" in
    # Unpack the package from folder $2 in a folder with special letters, and remember where its parts are.
    unpack)
        mkdir -p "$home"
        case "$RUNNER_OS" in
            Windows)
                cp "$2"/JournalDock-*.zip "$home/"
                (cd "$home" && /c/Windows/System32/tar.exe -xf JournalDock-*.zip)
                programs="$home/JournalDock" data="$home/JournalDock" cli=journaldock-cli
                ;;
            macOS)
                hdiutil attach "$2"/JournalDock-*.dmg -mountpoint "$RUNNER_TEMP/image" -nobrowse -quiet
                cp -R "$RUNNER_TEMP/image/JournalDock.app" "$home/"
                hdiutil detach "$RUNNER_TEMP/image" -quiet
                programs="$home/JournalDock.app/Contents/MacOS" cli=journaldock-cli
                data="$HOME/Library/Application Support/JournalDock"
                ;;
            *)
                tar -xf "$2"/JournalDock-*.tar.gz -C "$home"
                programs="$home/JournalDock" data="$home/JournalDock" cli=journaldock
                ;;
        esac
        printf '%s\n' "PROGRAMS=$programs" "DATA=$data" "CLI=$programs/$cli" >> "$GITHUB_ENV"
        ;;

    # Check that the site answers.
    visit)
        port=$(awk '/^\[app\]/ { app = 1 } app && /^port/ { print $3; exit }' "$DATA/data/config/journaldock.toml")
        curl --fail --silent --show-error --output /dev/null "http://localhost:$port/"
        ;;

    # Check that starting prints a setup link, in the output in file $2, and that only the link opens the setup.
    setup)
        link=$(grep -o 'http://[^ ]*/setup/open?[^ ]*' "$2" | tr -d '\r')
        cookies="$RUNNER_TEMP/cookies.txt"
        curl --fail --silent --show-error --location --cookie-jar "$cookies" --cookie "$cookies" "$link" | grep '"component":"Setup' > /dev/null
        status=$(curl --silent --output /dev/null --write-out '%{http_code}' "${link%/open*}")
        test "$status" = 403
        ;;

    # Store text and bytes that are easily damaged on the way.
    fill)
        sql <<'SQL'
CREATE TABLE ci_sample (id INT PRIMARY KEY, words TEXT, bytes BLOB);
CREATE TRIGGER ci_trigger BEFORE INSERT ON ci_sample FOR EACH ROW SET NEW.words = COALESCE(NEW.words, 'empty');
INSERT INTO ci_sample VALUES (1, 'Jurnal “ilmiah” 日本 😀 \\! \'; -- \r\n\\n', X'00FF0A0D1A5C2700'), (2, NULL, REPEAT(CHAR(0), 999));
SQL
        mkdir -p "$DATA/data/files/private/1/Sub"
        printf 'manuscript\r\n\0' > "$DATA/data/files/private/1/Sub/a.bin"
        ;;

    drop-trigger)
        sql -e 'DROP TRIGGER IF EXISTS ci_trigger'
        ;;

    # Print what `fill` stored, to compare it after a restore.
    show)
        sql -e 'SELECT id, HEX(words), HEX(bytes) FROM ci_sample ORDER BY id'
        sql -e 'SELECT trigger_name FROM information_schema.triggers WHERE trigger_schema = "journaldock"'
        (cd "$DATA/data/files" && find . -type f | sort | while read -r file; do echo "$file $(cksum < "$file")"; done)
        grep '^app_key' "$DATA/data/config/secrets.toml" | cksum
        ;;

    *)
        echo "Unknown helper: $1" >&2
        exit 1
        ;;
esac
