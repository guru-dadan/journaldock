// Makes the pages of the GitHub wiki from docs/, so that every text is written only once.
// Usage: node packaging/wiki.mjs FOLDER

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, posix } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const repository = 'https://github.com/guru-dadan/journaldock';
const folder = process.argv[2];
if (!folder) {
    console.error('Usage: node packaging/wiki.mjs FOLDER');
    process.exit(1);
}

const sections = {
    'Using JournalDock': {
        'getting-started.md': 'Getting started',
        'panel-and-cli.md': 'Panel and CLI',
        'backup-and-updates.md': 'Backup and updates',
        'troubleshooting.md': 'Troubleshooting',
        'faq.md': 'FAQ',
    },
    'Setting it up': {
        'system-requirements.md': 'System requirements',
        'configuration.md': 'Configuration',
        'database.md': 'Database',
        'storage.md': 'Storage',
        'security.md': 'Security',
    },
};
const pages = Object.assign({}, ...Object.values(sections));
const address = (file) => `${repository}/wiki/${pages[file].replaceAll(' ', '-')}`;

// Links between pages stay in the wiki, and all others go to the repository.
function convert(text, from) {
    return text.replace(/\]\((?!https?:|#|mailto:)([^)#\s]+)(#[^)\s]*)?\)/g, (_, path, anchor = '') => {
        const target = posix.normalize(posix.join(from, path));
        const page = target.startsWith('docs/') ? target.slice(5) : '';
        return `](${page in pages ? address(page) : `${repository}/blob/main/${target}`}${anchor})`;
    });
}

const read = (file) => readFileSync(join(root, file), 'utf8').replaceAll('\r\n', '\n');
const write = (name, text) => writeFileSync(join(folder, `${name}.md`), `${text.trim()}\n`);

mkdirSync(folder, { recursive: true });
for (const [file, title] of Object.entries(pages)) {
    // The wiki shows the title by itself.
    write(title.replaceAll(' ', '-'), convert(read(`docs/${file}`).replace(/^# .*\n/, ''), 'docs'));
}

const list = Object.entries(sections)
    .map(([name, files]) =>
        [`**${name}**`, '', ...Object.entries(files).map(([file, title]) => `- [${title}](${address(file)})`)].join(
            '\n',
        ),
    )
    .join('\n\n');
const developers = [
    '**Developers**',
    '',
    `- [Developer guide](${repository}/blob/main/docs/development.md)`,
    `- [Architecture](${repository}/blob/main/docs/architecture.md)`,
    `- [Roadmap](${repository}/blob/main/ROADMAP.md) (in Indonesian)`,
    `- [Report a problem](${repository}/issues)`,
].join('\n');

// The introduction of the README, up to its first heading.
const introduction = read('README.md').split('# JournalDock\n')[1].split('\n## ')[0];
write(
    'Home',
    `![JournalDock](${repository.replace('github.com', 'raw.githubusercontent.com')}/main/assets/banner.svg)\n\n${convert(introduction, '.').trim()}\n\n${list}\n\n${developers}`,
);
write('_Sidebar', `[Home](${repository}/wiki)\n\n${list}\n\n${developers}`);
write(
    '_Footer',
    `These pages are made from the [docs folder](${repository}/tree/main/docs). Suggest changes there, because edits here are replaced.`,
);
