// Bundles the real deviceStatus() in memory; it has no platform dependencies.
import assert from "node:assert/strict";
import test from "node:test";
import {dirname} from "node:path";
import {fileURLToPath} from "node:url";
import {build} from "esbuild";

const repoRoot = dirname(dirname(fileURLToPath(import.meta.url)));
const bundle = await build({
    stdin: {contents: `export {deviceStatus, DeviceStatus} from "./src/api/SyncthingApi";`, resolveDir: repoRoot, loader: "js"},
    bundle: true, write: false, format: "esm", platform: "node", target: "node18",
});
const {deviceStatus, DeviceStatus} = await import(
    `data:text/javascript;base64,${Buffer.from(bundle.outputFiles[0].text).toString("base64")}`);

const ID = "DEVICE-1";
const device = {deviceID: ID};
const folders = {docs: {id: "docs", devices: [{deviceID: ID}]}};
const connected = (isConnected) => ({connections: {[ID]: {connected: isConnected}}});
const completion = (total) => ({total, needBytes: 0, needItems: 0, folders: {}});

test("a connected device at 100% completion is up to date", () => {
    assert.equal(deviceStatus(device, folders, connected(true), completion(100)), DeviceStatus.InSync);
});

test("a connected device below 100% completion is syncing", () => {
    assert.equal(deviceStatus(device, folders, connected(true), completion(95)), DeviceStatus.Syncing);
});

test("a disconnected device is disconnected whatever its completion", () => {
    assert.equal(deviceStatus(device, folders, connected(false), completion(100)), DeviceStatus.Disconnected);
});
