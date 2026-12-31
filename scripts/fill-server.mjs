// Enters a server into a program the way the container does, for checks.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { changes, programInfo, serverBlock } from "../container/src/server-block.js";

const [from, to, address, root] = process.argv.slice(2);
const info = programInfo(from);
if (!info || info.at === null) throw new Error("this program belongs to a fixed server");
const file = readFileSync(from);
for (const [at, bytes] of changes(info, serverBlock(address, root))) bytes.copy(file, at);
mkdirSync(dirname(to), { recursive: true });
writeFileSync(to, file);
