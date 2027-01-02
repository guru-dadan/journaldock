// Serve one folder the way GitHub serves the files of a release.
// Usage: node serve.mjs FOLDER PORT
import { createReadStream, existsSync } from 'node:fs';
import { createServer } from 'node:http';
import path from 'node:path';

const [folder, port] = process.argv.slice(2);

createServer((request, response) => {
    const file = path.join(folder, path.posix.basename(request.url));
    if (!/^\/releases\/(latest\/download|download\/v[\d.]+)\/[^/]+$/.test(request.url) || !existsSync(file)) {
        response.writeHead(404).end();
        return;
    }
    createReadStream(file).pipe(response.writeHead(200));
}).listen(Number(port), '127.0.0.1');
