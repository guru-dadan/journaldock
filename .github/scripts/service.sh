#!/usr/bin/env bash
# Try JournalDock as a systemd service on Ubuntu. Needs sudo, and the stopped package from package.sh.
set -euo pipefail

here=$(dirname "$0")
unit=/etc/systemd/system/journaldock.service

step() { echo "== $*"; }
visit() { bash "$here/package.sh" visit; }
main_process() { systemctl show --property MainPID --value journaldock; }

# The command in the arguments must fail, and say $1.
refused() {
    local words=$1 output
    shift
    if output=$("$@" 2>&1); then echo "This should fail: $*"; exit 1; fi
    echo "$output"
    grep -qF -- "$words" <<< "$output"
}

# Wait until the status command succeeds, which needs the site, the database, and the workers.
wait_until_running() {
    for _ in $(seq 60); do
        if "$@" > /dev/null 2>&1; then return; fi
        sleep 1
    done
    "$@"
}

# Every program and every file in the data must belong to user $1, and not to root.
check_owner() {
    local processes
    processes=$(xargs -n1 ps -o user:32=,args= -p < /sys/fs/cgroup/system.slice/journaldock.service/cgroup.procs || true)
    echo "$processes"
    test "$(wc -l <<< "$processes")" -ge 5
    if grep -v "^$1 " <<< "$processes"; then echo 'This runs as another user.'; exit 1; fi
    test -z "$(sudo find "$DATA/data" "$DATA/mysql" ! -user "$1" -print -quit)"
}

step 'Install with sudo: the service runs as this user'
sudo "$CLI" --install | tee "$RUNNER_TEMP/service.txt"
bash "$here/package.sh" setup "$RUNNER_TEMP/service.txt"
systemctl is-enabled journaldock
wait_until_running "$CLI" --status
check_owner "$(id -un)"

step 'A worker that stops is started again while the site stays up'
pkill -KILL -f 'journaldock-server queue:work'
visit
sleep 1
wait_until_running "$CLI" --status
grep 'The queue worker' "$DATA/data/logs/journaldock.log" || sudo journalctl -u journaldock | grep 'The queue worker'

step 'systemd starts everything again after a crash'
before=$(main_process)
sudo kill -KILL "$before"
for _ in $(seq 60); do
    now=$(main_process)
    if [ "$now" != 0 ] && [ "$now" != "$before" ]; then break; fi
    sleep 1
done
test "$now" != "$before"
wait_until_running "$CLI" --status
check_owner "$(id -un)"

step 'Without sudo, the service cannot be stopped by accident'
for command in --start --stop --restart --quit --remove-service; do refused sudo "$CLI" "$command"; done
refused sudo "$CLI" --set-port 8091
visit

step 'Change the port, back up, and restore'
sudo "$CLI" --set-port 8090
curl --fail --silent --show-error --output /dev/null http://localhost:8090/
bash "$here/package.sh" show > "$RUNNER_TEMP/service-expected.txt"
sudo "$CLI" --backup "$RUNNER_TEMP/service.zip"
echo changed > "$DATA/data/files/private/1/Sub/a.bin"
sudo "$CLI" --restore "$RUNNER_TEMP/service.zip" --yes
bash "$here/package.sh" show | diff "$RUNNER_TEMP/service-expected.txt" -
printf '%s\n' "$BACKUP_PASSWORD" | sudo "$CLI" --backup --password "$RUNNER_TEMP/service.zip.age"
echo changed > "$DATA/data/files/private/1/Sub/a.bin"
before=$(main_process)
echo 'another password' | refused 'not the password' sudo "$CLI" --restore "$RUNNER_TEMP/service.zip.age" --yes
test "$before" = "$(main_process)"
printf '%s\n' "$BACKUP_PASSWORD" | sudo "$CLI" --restore "$RUNNER_TEMP/service.zip.age" --yes
bash "$here/package.sh" show | diff "$RUNNER_TEMP/service-expected.txt" -
refused missing.zip sudo "$CLI" --restore missing.zip --yes
sudo "$CLI" --restart
wait_until_running "$CLI" --status
check_owner "$(id -un)"

step 'Stop and remove the service'
sudo "$CLI" --stop
if systemctl is-active journaldock; then exit 1; fi
if sudo journalctl -u journaldock | grep 'was killed'; then exit 1; fi
sudo "$CLI" --start
visit
sudo "$CLI" --remove-service
test ! -e "$unit"
test -e "$DATA/data/config/secrets.toml"
"$CLI" --start
visit
"$CLI" --stop

step 'Root without sudo: a user of its own, and a folder with awkward letters'
as_root=(sudo env -u SUDO_USER)
package=$(ls dist/JournalDock-*.tar.gz)
sudo tar -xf "$package" -C /root --no-same-owner
refused 'cannot read the folder' "${as_root[@]}" /root/JournalDock/journaldock --install
sudo rm -r /root/JournalDock
first=$CLI
folder='/opt/Jurnal 100% $HOME é'
sudo mkdir "$folder"
sudo tar -xf "$package" -C "$folder" --no-same-owner
export DATA="$folder/JournalDock"
refused 'does not run as root' "${as_root[@]}" "$DATA/journaldock" --start
"${as_root[@]}" "$DATA/journaldock" --install
wait_until_running sudo "$DATA/journaldock" --status
check_owner journaldock
test -z "$(sudo find "$DATA/app" "$DATA/journaldock" ! -user root -print -quit)"
refused 'Another JournalDock' sudo "$first" --install
refused 'No user has the email address' sudo "$DATA/journaldock" --reset-password nobody@example.com
sudo "$DATA/journaldock" --remove-service
test ! -e "$unit"
