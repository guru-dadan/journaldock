// Pack a folder made by package.mjs into the file people download, next to that folder.
// Usage: node packaging/archive.mjs [package folder]
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..');
const folder = path.resolve(process.argv[2] ?? path.join(root, 'dist', 'JournalDock'));
const windows = process.platform === 'win32';
const system = { win32: 'windows', darwin: 'macos', linux: 'linux' }[process.platform];

if (['data', 'mysql'].some((name) => existsSync(path.join(folder, name)))) {
    console.error(`${folder} has already been used and may contain passwords. Build a new package first.`);
    process.exit(1);
}

const version = execFileSync(process.execPath, [path.join(root, 'packaging', 'version.mjs')], {
    encoding: 'utf8',
}).trim();
const name = `JournalDock-${version}-${system}-${process.arch}.${windows ? 'zip' : 'tar.gz'}`;

// Windows has its own tar, which can write ZIP files. The one from Git can't.
const tar = windows ? path.join(process.env.SystemRoot, 'System32', 'tar.exe') : 'tar';
execFileSync(tar, [windows ? '-acf' : '-czf', name, path.basename(folder)], {
    cwd: path.dirname(folder),
    env: { ...process.env, COPYFILE_DISABLE: '1' }, // Keeps macOS from adding ._ files.
    stdio: 'inherit',
});

console.log(path.join(path.dirname(folder), name));
