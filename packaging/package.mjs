// Assemble a portable JournalDock folder from a finished release build.
// Usage: node packaging/package.mjs [output folder]
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..');
const output = path.resolve(process.argv[2] ?? path.join(root, 'dist', 'JournalDock'));
const suffix = process.platform === 'win32' ? '.exe' : '';

if (existsSync(output) && readdirSync(output).length > 0) {
    console.error(`${output} is not empty. Choose another folder or empty it first.`);
    process.exit(1);
}

// A macOS application keeps its programs and its other files in separate folders.
const mac = process.platform === 'darwin';
const bundle = path.join(output, 'JournalDock.app', 'Contents');
const programs = mac ? path.join(bundle, 'MacOS') : output;
const resources = mac ? path.join(bundle, 'Resources') : output;
const copy = (from, to, folder = resources) =>
    cpSync(path.join(root, from), path.join(folder, to), { recursive: true });

mkdirSync(path.join(resources, 'app'), { recursive: true });
if (process.platform === 'linux') {
    copy('target/release/journaldock-cli', 'journaldock', programs);
} else {
    copy(`target/release/journaldock-panel${suffix}`, `JournalDock${suffix}`, programs);
    copy(`target/release/journaldock-cli${suffix}`, `journaldock-cli${suffix}`, programs);
}
copy(`target/release/journaldock-server${suffix}`, `app/journaldock-server${suffix}`);
copy('public', 'app/public');
copy('resources/views', 'app/resources/views');
copy('docs', 'docs');
copy('licenses', 'licenses');
copy('LICENSE', 'licenses/JournalDock-Apache-2.0.txt');
if (process.platform === 'linux') rmSync(path.join(resources, 'licenses', 'Slint-Royalty-free-2.0.md'));
if (existsSync(path.join(root, 'lang'))) copy('lang', 'app/lang');

if (process.platform === 'win32') {
    const runtime = findRuntime();
    for (const file of ['msvcp140.dll', 'msvcp140_atomic_wait.dll', 'vcruntime140.dll', 'vcruntime140_1.dll']) {
        cpSync(path.join(runtime, file), path.join(output, 'app', 'runtime', file));
    }
}

if (process.platform === 'linux') {
    const libraries = execFileSync('/sbin/ldconfig', ['-p'], { encoding: 'utf8' });
    for (const [file, owner] of [
        ['libaio.so.1', 'libaio1'],
        ['libnuma.so.1', 'libnuma1'],
    ]) {
        const found = libraries.match(new RegExp(`^\\s*${file} \\(.*x86-64.*\\) => (.+)$`, 'm'))?.[1];
        if (!found) {
            console.error(`${file} was not found. Run: sudo apt-get install ${owner}`);
            process.exit(1);
        }
        cpSync(realpathSync(found), path.join(output, 'app', 'runtime', file));
        cpSync(`/usr/share/doc/${owner}/copyright`, path.join(output, 'licenses', `${owner}.txt`));
    }
}

if (mac) finishBundle();

console.log(output);

// Apple Silicon only runs signed programs. This signature proves nothing about who made them.
function finishBundle() {
    const run = (program, ...options) => execFileSync(program, options, { stdio: ['ignore', 'ignore', 'inherit'] });
    const version = execFileSync(process.execPath, [path.join(root, 'packaging', 'version.mjs')], { encoding: 'utf8' });
    const information = readFileSync(path.join(root, 'packaging', 'macos-info.plist'), 'utf8');
    writeFileSync(path.join(bundle, 'Info.plist'), information.replaceAll('VERSION', version.trim()));

    const icons = path.join(output, 'icon.iconset');
    mkdirSync(icons);
    for (const size of [16, 32, 128, 256, 512]) {
        for (const [pixels, name] of [
            [size, `icon_${size}x${size}.png`],
            [size * 2, `icon_${size}x${size}@2x.png`],
        ]) {
            const source = path.join(root, 'launcher/panel/assets/icon.png');
            run('sips', '-z', String(pixels), String(pixels), source, '--out', path.join(icons, name));
        }
    }
    run('iconutil', '-c', 'icns', icons, '-o', path.join(resources, 'icon.icns'));
    rmSync(icons, { recursive: true });

    run('codesign', '--force', '--sign', '-', path.join(resources, 'app', 'journaldock-server'));
    run('codesign', '--force', '--sign', '-', path.join(programs, 'journaldock-cli'));
    run('codesign', '--force', '--sign', '-', path.dirname(bundle));
    run('codesign', '--verify', '--deep', '--strict', path.dirname(bundle));
}

// Microsoft allows these files to be shipped next to the program that uses them.
function findRuntime() {
    const roots = [process.env.ProgramFiles, process.env['ProgramFiles(x86)']].filter(Boolean);
    const list = (folder) => (existsSync(folder) ? readdirSync(folder).map((name) => path.join(folder, name)) : []);
    const found = roots
        .flatMap((base) => list(path.join(base, 'Microsoft Visual Studio')))
        .flatMap(list)
        .flatMap((edition) => list(path.join(edition, 'VC', 'Redist', 'MSVC')))
        .flatMap((version) => list(path.join(version, 'x64')))
        .filter((folder) => /Microsoft\.VC\d+\.CRT$/.test(folder))
        .sort((a, b) => a.localeCompare(b, 'en', { numeric: true }));

    if (found.length === 0) {
        console.error('The Visual C++ runtime was not found. Install Visual Studio Build Tools.');
        process.exit(1);
    }

    return found.at(-1);
}
