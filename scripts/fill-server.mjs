// Enters a server into a program the way the container does, for checks.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { programInfo, serverBlock } from "../container/src/server-block.js";

const [from, to, address, root] = process.argv.slice(2);
const at = programInfo(from)?.at ?? null;
if (at === null) throw new Error("this program belongs to a fixed server");
const file = readFileSync(from);
serverBlock(address, root).copy(file, at);
mkdirSync(dirname(to), { recursive: true });
writeFileSync(to, file);
