// Print the version shared by every program, and check it against a release tag when one is given.
// Usage: node packaging/version.mjs [tag]
import { readFileSync } from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..');
const files = ['Cargo.toml', 'launcher/core/Cargo.toml', 'launcher/cli/Cargo.toml', 'launcher/panel/Cargo.toml'];
const versions = files.map((file) => readFileSync(path.join(root, file), 'utf8').match(/^version = "(.+)"$/m)?.[1]);
const [version] = versions;
const tag = process.argv[2];

if (!version || versions.some((other) => other !== version)) {
    console.error(`The Cargo.toml files must have the same version, but have: ${versions.join(', ')}.`);
    process.exit(1);
}

if (tag && tag !== `v${version}`) {
    console.error(`The tag ${tag} does not match version ${version}. Use the tag v${version}.`);
    process.exit(1);
}

console.log(version);
