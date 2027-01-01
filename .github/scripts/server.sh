#!/usr/bin/env bash
# Move the data of the running package to MySQL in containers, and back. Needs Docker.
set -euo pipefail

password='T3st #"\ only'
here=$(dirname "$0")

serve() {
    docker run -d --name "$1" -p "127.0.0.1:$2:3306" -e MYSQL_ROOT_PASSWORD=only-for-this-test \
        -e MARIADB_ROOT_PASSWORD=only-for-this-test "$3" > /dev/null
}

root() {
    docker exec -i -e MYSQL_PWD=only-for-this-test new mysql --default-character-set=utf8mb4 -N -h127.0.0.1 -uroot "$@"
}

database() {
    printf '%s\n' "$password" | "$CLI" --database "$1" --host localhost --port "$2" --name journal --user editor
}

# Expect a refusal that mentions $1.
refused() {
    local words=$1
    shift
    if "$@" > "$RUNNER_TEMP/refusal.txt" 2>&1; then
        echo "This should have been refused: $*" >&2
        exit 1
    fi
    cat "$RUNNER_TEMP/refusal.txt"
    grep -q "$words" "$RUNNER_TEMP/refusal.txt"
}

# A server with a certificate for its own name, as an administrator would set it up.
certificates="$RUNNER_TEMP/certificates"
mkdir -p "$certificates"
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj '/CN=Test authority' \
    -keyout "$certificates/ca-key.pem" -out "$certificates/ca.pem" 2> /dev/null
openssl req -newkey rsa:2048 -nodes -subj '/CN=localhost' \
    -keyout "$certificates/key.pem" -out "$certificates/request.pem" 2> /dev/null
openssl x509 -req -days 2 -in "$certificates/request.pem" -CA "$certificates/ca.pem" -CAkey "$certificates/ca-key.pem" \
    -CAcreateserial -extfile <(echo 'subjectAltName=DNS:localhost') -out "$certificates/certificate.pem" 2> /dev/null
chmod 644 "$certificates"/*.pem

docker run -d --name new -p 127.0.0.1:33306:3306 -v "$certificates:/certificates:ro" \
    -e MYSQL_ROOT_PASSWORD=only-for-this-test mysql:9.7 --ssl-ca=/certificates/ca.pem \
    --ssl-cert=/certificates/certificate.pem --ssl-key=/certificates/key.pem > /dev/null
serve old 33307 mysql:8.4
serve maria 33308 mariadb:11.8
for _ in $(seq 60); do
    if root -e 'SELECT 1' > /dev/null 2>&1; then break; fi
    sleep 2
done
root << 'SQL'
CREATE DATABASE journal;
CREATE USER 'editor'@'%' IDENTIFIED BY 'T3st #"\\ only' REQUIRE SSL;
GRANT ALL PRIVILEGES ON journal.* TO 'editor'@'%';
SQL

refused 'MySQL 8.4' database test 33307
refused 'MariaDB' database test 33308
database test 33306

# The application has no triggers, and one that belongs to another user can't move.
bash "$here/package.sh" drop-trigger
bash "$here/package.sh" show > "$RUNNER_TEMP/before.txt"

# From here on, the certificate of the server is checked as well.
cp "$certificates/ca.pem" "$DATA/data/config/database-ca.pem"
database use-server 33306
bash "$here/package.sh" visit
test "$(root journal -e 'SELECT HEX(words), HEX(bytes) FROM ci_sample ORDER BY id' | sha256sum)" = \
    "$(grep -P '^\d+\t' "$RUNNER_TEMP/before.txt" | cut -f2- | sha256sum)"

"$CLI" --database use-bundled
bash "$here/package.sh" visit
bash "$here/package.sh" show | diff "$RUNNER_TEMP/before.txt" -
docker rm -f new old maria > /dev/null
echo "The data moved to the server and back."
