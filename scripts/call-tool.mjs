#!/usr/bin/env node
// Call one tool on a local build of the MCP server and print its result, for trying a tool
// before it's released.
//
//   node scripts/call-tool.mjs <server binary> <tool> <arguments.json>
//
// e.g. node scripts/call-tool.mjs target/release/scion-slicer-mcp slice_ctb args.json
// Exits 1 if the tool reports an error.

import { spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';

const [bin, tool, argsFile] = process.argv.slice(2);
if (!bin || !tool) {
  console.error('usage: node scripts/call-tool.mjs <server binary> <tool> [arguments.json]');
  process.exit(2);
}
const args = argsFile ? JSON.parse(readFileSync(argsFile, 'utf8')) : {};
const server = spawn(bin, [], {
  stdio: ['pipe', 'pipe', 'inherit'],
  env: { ...process.env, SCION_SLICER_NO_UPDATE_CHECK: '1' },
});
const send = (message) => server.stdin.write(JSON.stringify({ jsonrpc: '2.0', ...message }) + '\n');
let buffer = '';
server.stdout.on('data', (chunk) => {
  buffer += chunk;
  let newline;
  while ((newline = buffer.indexOf('\n')) >= 0) {
    const message = JSON.parse(buffer.slice(0, newline));
    buffer = buffer.slice(newline + 1);
    if (message.id === 1) {
      send({ method: 'notifications/initialized' });
      send({ id: 2, method: 'tools/call', params: { name: tool, arguments: args } });
    } else if (message.id === 2) {
      if (message.error) console.error(JSON.stringify(message.error));
      for (const block of message.result?.content ?? []) console.log(block.text);
      server.kill();
      process.exitCode = message.error || message.result?.isError ? 1 : 0;
    }
  }
});
send({
  id: 1,
  method: 'initialize',
  params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'call-tool', version: '0' } },
});
