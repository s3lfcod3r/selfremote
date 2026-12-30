// Makes room for a server in a signed app. The signature stays valid:
//   node scripts/apk-room.mjs signed.apk SelfRemote-Hilfe.apk
import { readFileSync, writeFileSync } from "node:fs";
import { addRoom } from "../container/src/apk-block.js";
import { serverBlock } from "../container/src/server-block.js";

const [from, to] = process.argv.slice(2);
writeFileSync(to, addRoom(readFileSync(from), serverBlock()));
