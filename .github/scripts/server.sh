#!/usr/bin/env bash
# Move the data of the running package to MySQL in containers, and back. Needs Docker.
set -Eeuo pipefail

# Everyone can read an annotation, but only people with an account can read the log.
trap 'echo "::error::server.sh stopped at line $LINENO: $(tail -n 1 "$RUNNER_TEMP/last.txt" 2> /dev/null)"' ERR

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
    printf '%s\n' "$password" | "$CLI" --database "$1" --host localhost --port "$2" --name journal --user editor 2>&1 |
        tee "$RUNNER_TEMP/last.txt"
}

# Expect a refusal that mentions $1.
refused() {
    local words=$1
    shift
    if "$@"; then
        echo "This should have been refused: $*" >&2
        return 1
    fi
    grep -q "$words" "$RUNNER_TEMP/last.txt"
}

# Wait until the server on port $1 greets, which it only does once its first start is complete.
greets() {
    for _ in $(seq 60); do
        if [ "$(timeout 2 head -c 5 < "/dev/tcp/127.0.0.1/$1" 2> /dev/null | wc -c)" = 5 ]; then return; fi
        sleep 2
    done
    echo "The server on port $1 does not answer." | tee "$RUNNER_TEMP/last.txt"
    return 1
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
for port in 33306 33307 33308; do greets "$port"; done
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
