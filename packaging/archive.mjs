// Pack a folder made by package.mjs into the files people download, next to that folder.
// Usage: node packaging/archive.mjs [package folder]
import { execFileSync } from 'node:child_process';
import { existsSync, symlinkSync } from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..');
const folder = path.resolve(process.argv[2] ?? path.join(root, 'dist', 'JournalDock'));
const output = path.dirname(folder);

if (['data', 'mysql'].some((name) => existsSync(path.join(folder, name)))) {
    console.error(`${folder} has already been used and may contain passwords. Build a new package first.`);
    process.exit(1);
}

const run = (program, options) =>
    execFileSync(program, options, { cwd: output, stdio: ['ignore', 'ignore', 'inherit'] });
const version = execFileSync(process.execPath, [path.join(root, 'packaging', 'version.mjs')], {
    encoding: 'utf8',
}).trim();
const name = (system, ending) => `JournalDock-${version}-${system}-${process.arch}${ending}`;

if (process.platform === 'win32') {
    // Windows has its own tar, which can write ZIP files. The one from Git can't.
    const tar = path.join(process.env.SystemRoot, 'System32', 'tar.exe');
    run(tar, ['-acf', name('windows', '.zip'), path.basename(folder)]);
    console.log(path.join(output, name('windows', '.zip')));

    const compiler = [process.env['ProgramFiles(x86)'], path.join(process.env.LOCALAPPDATA ?? '', 'Programs')]
        .map((base) => path.join(base ?? '', 'Inno Setup 6', 'ISCC.exe'))
        .find((file) => existsSync(file));
    if (compiler) {
        const script = path.join(root, 'packaging', 'windows-installer.iss');
        run(compiler, ['/Q', `/DVersion=${version}`, `/DSource=${folder}`, `/DOutput=${output}`, script]);
        console.log(path.join(output, name('windows', '-setup.exe')));
    } else {
        console.error('The installer was not built, because Inno Setup 6 was not found.');
    }
} else if (process.platform === 'darwin') {
    // The update button uses this one, because it cannot open a disk image. The setting leaves out
    // extra files that only Apple's tar makes.
    process.env.COPYFILE_DISABLE = '1';
    run('tar', ['-czf', name('macos', '.tar.gz'), path.basename(folder)]);
    console.log(path.join(output, name('macos', '.tar.gz')));

    // People drag the application onto this link to install it.
    const link = path.join(folder, 'Applications');
    if (!existsSync(link)) symlinkSync('/Applications', link);
    const image = name('macos', '.dmg');
    run('hdiutil', ['create', '-volname', 'JournalDock', '-srcfolder', folder, '-format', 'UDZO', '-ov', image]);
    console.log(path.join(output, image));
} else {
    // Otherwise root would unpack it with the owner that the files have here...
    run('tar', ['--owner=0', '--group=0', '-czf', name('linux', '.tar.gz'), path.basename(folder)]);
    console.log(path.join(output, name('linux', '.tar.gz')));
}
