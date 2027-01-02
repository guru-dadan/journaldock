// Describe the packages in a folder for the update button. The result still needs a signature.
// Usage: node packaging/manifest.mjs VERSION FOLDER
import { createHash } from 'node:crypto';
import { createReadStream, existsSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pipeline } from 'node:stream/promises';

// Raise this when a version cannot use the data of an older one directly.
const minimum = '0.0.1';
const endings = { 'windows-x64': 'zip', 'linux-x64': 'tar.gz', 'macos-arm64': 'tar.gz', 'macos-x64': 'tar.gz' };
const [version, folder] = process.argv.slice(2);

if (!/^\d+\.\d+\.\d+$/.test(version ?? '') || !folder) {
    console.error('Usage: node packaging/manifest.mjs VERSION FOLDER');
    process.exit(1);
}

const packages = {};
for (const [system, ending] of Object.entries(endings)) {
    const file = path.join(folder, `JournalDock-${version}-${system}.${ending}`);
    if (!existsSync(file)) continue;
    const hash = createHash('sha256');
    await pipeline(createReadStream(file), hash);
    packages[system] = { size: statSync(file).size, sha256: hash.digest('hex') };
}

const manifest = { format: 1, version, minimum, packages };
writeFileSync(path.join(folder, 'manifest.json'), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(Object.keys(packages).join('\n'));
