#!/usr/bin/env bash
# Update a package to a next version and back, with failures on the way. Both versions are built here
# with a key and an address that only exist in this test.
# Usage: update.sh build|run|service, after the package was built and its data saved in backup.zip.
set -Eeuo pipefail

here=$(cd "$(dirname "$0")" && pwd)
work="$RUNNER_TEMP/updates"
port=8899
base="$work/Baru Ünïcode 日本/JournalDock"
served="$work/served"
suffix='' name=journaldock-cli
case "$RUNNER_OS" in
    Windows) suffix=.exe system=windows-x64 ending=zip ;;
    Linux) name=journaldock system=linux-x64 ending=tar.gz ;;
    *) system=macos-$([ "$(uname -m)" = arm64 ] && echo arm64 || echo x64) ending=tar.gz ;;
esac

trap 'echo "::error::update.sh stopped at line $LINENO"' ERR
trap '[ -z "${server:-}" ] || kill "$server"' EXIT
step() { echo "== $*"; }

# The programs inside package folder $1.
programs() { if [ "$RUNNER_OS" = macOS ]; then echo "$1/JournalDock.app/Contents/MacOS"; else echo "$1"; fi; }

pack() {
    local tar=tar
    if [ "$RUNNER_OS" = Windows ]; then tar=/c/Windows/System32/tar.exe; fi
    mkdir -p "$served/$2"
    (cd "$1/.." && COPYFILE_DISABLE=1 "$tar" -caf "$3" JournalDock)
    mv "$1/../$3" "$served/$2/"
    node packaging/manifest.mjs "$new" "$served/$2"
    echo "$secret" | target/release/journaldock-sign$suffix sign-file "$served/$2/manifest.json" --key "$work/test.key"
}

set_version() {
    for file in Cargo.toml launcher/{core,cli,panel}/Cargo.toml; do
        sed -i.bak "s/^version = \"$1\"$/version = \"$2\"/" "$file" && rm "$file.bak"
    done
}

expect_version() { test "$("$CLI" --version | tr -d '\r')" = "JournalDock $1"; }
show() { bash "$here/package.sh" show; }
visit() { bash "$here/package.sh" visit; }

# Serve the packages in folder $1, like GitHub does.
serve() {
    if [ -n "${server:-}" ]; then kill "$server"; wait "$server" || true; fi
    node "$here/serve.mjs" "$served/$1" "$port" &
    server=$!
    for _ in $(seq 50); do curl -s "http://127.0.0.1:$port/" > /dev/null && return; sleep 0.1; done
}

same_as_before() {
    expect_version "$old"
    visit
    show | diff "$RUNNER_TEMP/expected.txt" -
}

run=()
jd() { ${run[@]+"${run[@]}"} "$CLI" "$@"; }
work_folder() { if [ "$RUNNER_OS" = macOS ]; then echo "$base/.JournalDock-update"; else echo "$base/update"; fi; }

install_old() {
    mkdir -p "$(dirname "$base")" 2> /dev/null || true
    ${run[@]+"${run[@]}"} cp -R "$work/old/JournalDock" "$base"
    export DATA=$base CLI="$(programs "$base")/$name$suffix"
}

refuse_changed() {
    step 'A package that was changed after signing is refused'
    cp -R "$served/good" "$served/changed"
    printf x >> "$served/changed/JournalDock-$new-$system.$ending"
    serve changed
    if jd --update --yes; then exit 1; fi
    same_as_before
}

undo_broken() {
    step 'A version that does not work is undone'
    serve broken
    jd --update --check | grep "$new"
    if jd --update --yes > "$work/broken.txt" 2>&1; then cat "$work/broken.txt"; exit 1; fi
    cat "$work/broken.txt"
    grep 'is back, with all data' "$work/broken.txt"
    same_as_before
}

kill_halfway() {
    step 'An update that is killed halfway is undone at the next start'
    serve good
    # Without exec, the kill below would only reach the shell around it...
    (exec ${run[@]+"${run[@]}"} "$CLI" --update --yes) > "$work/killed.txt" 2>&1 &
    update=$!
    for _ in $(seq 3000); do
        if grep -qs '"stage": "replacing"' "$(work_folder)/update.json"; then break; fi
        sleep 0.05
    done
    sleep "${KILL_AFTER:-1}"
    # The brackets keep it from finding the sudo in front of itself.
    if [ "${#run[@]}" = 0 ]; then kill -9 "$update"; else sudo pkill -9 -f -- 'journaldock --update --ye[s]'; fi
    wait "$update" || true
    test -e "$(work_folder)/update.json"
}

update_and_back() {
    step 'An update, and the way back'
    serve good
    jd --update --yes
    expect_version "$new"
    visit
    show | diff "$RUNNER_TEMP/expected.txt" -
    jd --update --check | grep 'newest version'
    bash "$here/package.sh" drop-trigger
    jd --rollback --yes
    same_as_before
    if jd --rollback --yes; then exit 1; fi
}

secret='only for this test'
old=$(node packaging/version.mjs)
new=99.0.0

case "$1" in
    build)
        mkdir -p "$work"
        cargo build --release -p journaldock-sign
        echo "$secret" | target/release/journaldock-sign$suffix new-key "$work/test.key" --public "$work/test.pub"
        export JOURNALDOCK_TEST_UPDATES="$(tail -n 1 "$work/test.pub") http://127.0.0.1:$port/releases"
        launcher=(-p journaldock-cli -p journaldock-panel)

        # Another version only differs in the launcher, which saves building the whole server again.
        cargo build --release "${launcher[@]}"
        node packaging/package.mjs "$work/old/JournalDock"
        set_version "$old" "$new"
        cargo build --release "${launcher[@]}"
        node packaging/package.mjs "$work/new/JournalDock"
        pack "$work/new/JournalDock" good "JournalDock-$new-$system.$ending"
        # A program that refuses to migrate takes the place of the server.
        broken=$work/new/JournalDock
        if [ "$RUNNER_OS" = macOS ]; then broken=$broken/JournalDock.app/Contents/Resources; fi
        cp "$(programs "$work/new/JournalDock")/$name$suffix" "$broken/app/journaldock-server$suffix"
        pack "$work/new/JournalDock" broken "JournalDock-$new-$system.$ending"
        set_version "$new" "$old"
        ;;

    run)
        mysql="$DATA/mysql"
        install_old
        export JOURNALDOCK_HOME=$base
        if [ "$RUNNER_OS" = macOS ]; then
            export DATA="$work/home" JOURNALDOCK_HOME="$work/home"
            mkdir -p "$DATA"
        fi
        cp -R "$mysql" "$DATA/mysql"
        jd --restore "$RUNNER_TEMP/backup.zip" --yes
        jd --start
        same_as_before

        refuse_changed
        undo_broken
        kill_halfway
        jd --start | tee "$work/recovered.txt"
        grep 'was interrupted' "$work/recovered.txt"
        same_as_before
        update_and_back

        jd --stop
        ls -a "$(work_folder)"
        if grep 'was killed' "$DATA/data/logs/journaldock.log"; then exit 1; fi
        ;;

    # The same as a systemd service, where either root or the user of the service owns the programs.
    service)
        mysql="$DATA/mysql"
        run=(sudo)
        # Everyone may write in /opt on GitHub's computers, and then JournalDock rightly does not trust it.
        sudo chmod go-w /opt
        for owner in root "$(id -un)"; do
            step "A service with programs that belong to $owner"
            base="/opt/Baru Ünïcode 日本/$owner"
            sudo mkdir -p "$(dirname "$base")"
            install_old
            sudo chown -R "$owner:" "$base"
            sudo cp -R "$mysql" "$base/mysql"
            jd --install
            jd --restore "$RUNNER_TEMP/backup.zip" --yes
            same_as_before
            if [ "$owner" = root ]; then
                grep 'ExecStartPre=+' /etc/systemd/system/journaldock.service
                if "$CLI" --update --yes; then echo 'This needs sudo.'; exit 1; fi
                # Root must not leave a log that the service cannot write.
                sudo rm -f "$base/data/logs/journaldock.log"
                undo_broken
                test -z "$(sudo find "$base/data" ! -user "$(id -un)" -print -quit)"
                kill_halfway
                # After a power failure, systemd is the first one to start it.
                sudo systemctl start journaldock
                for _ in $(seq 60); do "$CLI" --status > /dev/null && break; sleep 1; done
                sudo journalctl -u journaldock | grep 'was interrupted'
                same_as_before
            else
                grep 'ExecStartPre="' /etc/systemd/system/journaldock.service
            fi
            update_and_back
            "$CLI" --status
            test -z "$(sudo find "$base/app" "$CLI" ! -user "$owner" -print -quit)"
            test -z "$(sudo find "$base/data" ! -user "$(id -un)" -print -quit)"
            jd --remove-service
        done
        ;;

    *)
        echo "Unknown action: $1" >&2
        exit 1
        ;;
esac
