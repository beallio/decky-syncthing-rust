// Bundle only the production functions under test; children and platform APIs are boundaries.
import assert from "node:assert/strict";
import {beforeEach, test} from "node:test";
import {dirname} from "node:path";
import {fileURLToPath} from "node:url";
import {build} from "esbuild";

const repoRoot = dirname(dirname(fileURLToPath(import.meta.url)));
const fixtures = {
    react: `
export const Fragment = Symbol("Fragment");
export function createElement(type, props, ...children) {
    return {type, props: {...props, ...(children.length ? {
        children: children.length === 1 ? children[0] : children,
    } : {})}};
}
export const isValidElement = (node) => !!node && typeof node === "object" && "type" in node;
let current;
export function useState(initial) {
    const owner = current;
    const index = owner.cursor++;
    if (!(index in owner.values)) owner.values[index] = initial;
    return [owner.values[index], (value) => {
        owner.values[index] = typeof value === "function" ? value(owner.values[index]) : value;
    }];
}
export function useMemo(factory, deps) {
    const index = current.cursor++;
    const previous = current.values[index];
    if (previous && previous.deps.every((dep, i) => Object.is(dep, deps[i]))) return previous.value;
    const value = factory();
    current.values[index] = {value, deps};
    return value;
}
export function useEffect(effect) {
    const index = current.cursor++;
    if (index in current.values) return;
    current.values[index] = true;
    current.effects.push(effect);
}
// Each fixture calls just one component; children are never mounted by a renderer.
export function fixture(Component, props = {}) {
    const owner = {values: [], cursor: 0, effects: []};
    return {
        effects: owner.effects,
        render() {
            owner.cursor = 0;
            current = owner;
            try { return Component(props); } finally { current = undefined; }
        },
    };
}
const React = {createElement, Fragment};
globalThis.window = {SP_REACT: React};
export default React;
`,
    state: `
export const state = {};
export function reset() {
    Object.assign(state, {calls: [], navigation: [], modals: [], save: undefined, reload: undefined,
        settingsJson: undefined, loadError: undefined, watchdog: true, syncthing: "running", wait: undefined,
        restart: undefined});
}
`,
    ui: `
import {state} from "test-state";
export const DialogBody = "DialogBody";
export const DialogControlsSection = "DialogControlsSection";
export const Field = "Field";
export const DialogButton = "DialogButton";
export const ConfirmModal = "ConfirmModal";
export const showModal = (modal) => state.modals.push(modal);
export const QuickAccessTab = {Decky: Symbol("Decky")};
export const Router = {
    CloseSideMenus: () => state.navigation.push(["close"]),
    Navigate: (...args) => state.navigation.push(["navigate", ...args]),
};
export const Navigation = {
    NavigateBack: () => state.navigation.push(["back"]),
    OpenQuickAccessMenu: (tab) => state.navigation.push(["qam", tab]),
    NavigateToExternalWeb: (url) => state.navigation.push(["external", url]),
};
`,
    pluginApi: `
import {state} from "test-state";
export async function setSetting(setting, value) {
    state.calls.push(["setSetting", setting, value]);
    await state.save;
}
export async function getSettingsJson() {
    if (state.loadError) throw new Error(state.loadError);
    return state.settingsJson;
}
export async function restartWatchdog() {
    state.calls.push(["restartWatchdog"]);
    await state.restart;
}
export async function isWatchdogRunning() {
    if (state.watchdog instanceof Error) throw state.watchdog;
    return state.watchdog;
}
`,
    syncthingApi: `
export class SyncthingApi {
    constructor(apiKey) { this.apiKey = apiKey; }
}
`,
    syncthingLists: `
export const FolderRows = "FolderRows";
export const DeviceRows = "DeviceRows";
`,
    watchdogApi: `
import {state} from "test-state";
export class WatchdogApi {
    async getState() {
        if (state.syncthing instanceof Error) throw state.syncthing;
        return state.syncthing;
    }
    async reloadSettings() {
        state.calls.push(["reloadSettings"]);
        await state.reload;
    }
    async start() { state.calls.push(["start"]); }
    async stop() { state.calls.push(["stop"]); }
    async waitUntilUp() {
        state.calls.push(["waitUntilUp"]);
        await state.wait;
    }
}
`,
    children: `
export const Wizard = "Wizard";
export const Loader = "Loader";
export const FaWandMagic = "FaWandMagic";
export const FaCheckCircle = "FaCheckCircle";
export default "Child";
`,
};

const entry = `
export * as React from "react";
export * as ui from "@decky/ui";
export {state, reset} from "test-state";
export {SettingsPage} from "./src/components/settings/pages/SettingsPage";
export {SetupRouter} from "./src/components/setup/SetupRouter";
export {default as FinishPage} from "./src/components/setup/pages/FinishPage";
export {NATIVE_SETTINGS_ROUTE, NATIVE_SETUP_ROUTE} from "./src/consts";
`;
const bundle = await build({
    stdin: {contents: entry, resolveDir: repoRoot, loader: "js"},
    bundle: true,
    write: false,
    format: "esm",
    platform: "node",
    target: "node18",
    jsxFactory: "window.SP_REACT.createElement",
    jsxFragment: "window.SP_REACT.Fragment",
    loader: {".css": "text"},
    plugins: [{
        name: "content-boundaries",
        setup(api) {
            const stub = (filter, path) => api.onResolve({filter}, () => ({path, namespace: "fixture"}));
            stub(/^react$/, "react");
            stub(/^@decky\/ui$/, "ui");
            stub(/^test-state$/, "state");
            stub(/\/api\/PluginApi$/, "pluginApi");
            stub(/\/api\/WatchdogApi$/, "watchdogApi");
            stub(/\/api\/SyncthingApi$/, "syncthingApi");
            stub(/\/SyncthingLists$/, "syncthingLists");
            stub(/react-icons\/|\/(Setting|SettingDropdown|WithSuspense|Loader)$|\/wizard\/Wizard$/, "children");
            api.onResolve({filter: /^\.\/pages\/.+Page$/}, (args) => {
                if (args.importer.endsWith("setup/SetupRouter.tsx") && args.path !== "./pages/FinishPage") {
                    return {path: "children", namespace: "fixture"};
                }
            });
            api.onLoad({filter: /.*/, namespace: "fixture"}, (args) => ({
                contents: fixtures[args.path], loader: "js",
            }));
        },
    }],
});
// Import the in-memory bundle without creating temporary files.
const harness = await import(`data:text/javascript;base64,${Buffer.from(bundle.outputFiles[0].text).toString("base64")}`);
const {React, ui, state, SettingsPage, SetupRouter, FinishPage,
    NATIVE_SETTINGS_ROUTE, NATIVE_SETUP_ROUTE} = harness;

function find(node, predicate) {
    if (Array.isArray(node)) {
        for (const child of node) {
            const found = find(child, predicate);
            if (found) return found;
        }
    } else if (React.isValidElement(node)) {
        if (predicate(node)) return node;
        return find(node.props.children, predicate);
    }
}

function findAll(node, predicate, found = []) {
    if (Array.isArray(node)) {
        for (const child of node) findAll(child, predicate, found);
    } else if (React.isValidElement(node)) {
        if (predicate(node)) found.push(node);
        findAll(node.props.children, predicate, found);
    }
    return found;
}

function element(tree, type) {
    const result = find(tree, (node) => node.type === type);
    assert.ok(result, `expected ${String(type)}`);
    return result;
}

const action = (tree) => element(tree, ui.DialogButton).props.onClick;
const settle = () => new Promise((resolve) => setImmediate(resolve));

async function finishFixture(props = {}) {
    const fixture = React.fixture(FinishPage, props);
    assert.ok(element(fixture.render(), "Loader"));
    fixture.effects[0]();
    await settle();
    return fixture;
}

function captureTimers(run) {
    const original = globalThis.setTimeout;
    const timers = [];
    globalThis.setTimeout = (callback, delay) => {
        timers.push({callback, delay});
        return 0;
    };
    try { run(); } finally { globalThis.setTimeout = original; }
    return timers;
}

beforeEach(() => harness.reset());

const SETTINGS = {
    mode: "flatpak", service_name: "", flatpak_name: "me.kozec.syncthingtk", flatpak_binary: "syncthing",
    autostart: "gamescope", keep_running_on_desktop: true, port: 8384, api_key: "key",
    basic_auth_user: "", basic_auth_pass: "", is_setup: true,
};
// Setting rows by key, in page order, with their disabled state.
const rows = (tree) => findAll(tree, (node) => node.props.setting).map((node) => [node.props.setting, !!node.props.disabled]);
const button = (tree, text) => {
    const found = find(tree, (node) => node.type === ui.DialogButton && node.props.children === text);
    assert.ok(found, `expected ${text} button`);
    return found;
};
const subHeader = (tree, text) => find(tree, (node) => node.props.children === text);
const KEYS = ["autostart", "keep_running_on_desktop", "mode", "flatpak_name", "flatpak_binary", "service_name",
    "port", "api_key", "basic_auth_user", "basic_auth_pass"];

async function loadedSettingsPage(props, settings = SETTINGS) {
    state.settingsJson = JSON.stringify(settings);
    const fixture = React.fixture(SettingsPage, props);
    const loading = fixture.render();
    fixture.effects[0]();
    await settle();
    return {fixture, loading};
}

test("SettingsPage keeps every row in place while loading, then enables the rows that apply", async () => {
    const {fixture, loading} = await loadedSettingsPage();
    assert.deepEqual(rows(loading), KEYS.map((key) => [key, true]));
    assert.equal(button(loading, "Run Setup").props.disabled, undefined);
    assert.ok(!button(loading, "Restart Watchdog").props.disabled);

    assert.deepEqual(Object.fromEntries(rows(fixture.render())), {
        ...Object.fromEntries(KEYS.map((key) => [key, false])), service_name: true,
    });
});

test("SettingsPage saves a launch method change and swaps which launch rows are enabled", async () => {
    const {fixture} = await loadedSettingsPage();
    find(fixture.render(), (node) => node.props.setting === "mode").props.onChange("mode", "systemd_system");
    const enabled = Object.fromEntries(rows(fixture.render()));
    assert.deepEqual([enabled.flatpak_name, enabled.flatpak_binary, enabled.service_name], [true, true, false]);
    assert.equal(rows(fixture.render()).length, KEYS.length);
    await settle();
    assert.deepEqual(state.calls, [["setSetting", "mode", "systemd_system"], ["reloadSettings"]]);
});

test("SettingsPage Run Setup opens the native or the default setup route", () => {
    button(React.fixture(SettingsPage, {setupRoute: NATIVE_SETUP_ROUTE}).render(), "Run Setup").props.onClick();
    button(React.fixture(SettingsPage).render(), "Run Setup").props.onClick();
    assert.deepEqual(state.navigation, [
        ["close"], ["navigate", NATIVE_SETUP_ROUTE],
        ["close"], ["navigate", "/decky-syncthing-rust/setup"],
    ]);
});

test("SettingsPage restarts the watchdog only after confirmation", async () => {
    button(React.fixture(SettingsPage).render(), "Restart Watchdog").props.onClick();
    assert.deepEqual(state.calls, []);
    assert.equal(state.modals.length, 1);
    assert.equal(state.modals[0].type, ui.ConfirmModal);
    await state.modals[0].props.onOK();
    assert.deepEqual(state.calls, [["restartWatchdog"]]);
});

test("SettingsPage shows the watchdog status and keeps Restarting until the restart finishes", async () => {
    const fixture = React.fixture(SettingsPage);
    const status = () => find(fixture.render(), (node) => node.type === ui.Field && node.props.label === "Watchdog");
    assert.equal(status().props.description, "Checking…");
    const stopPolling = fixture.effects[1]();
    try {
        await settle();
        assert.equal(status().props.description, "Running");

        let finish;
        state.restart = new Promise((resolve) => { finish = resolve; });
        state.watchdog = false;
        button(fixture.render(), "Restart Watchdog").props.onClick();
        const restarting = state.modals[0].props.onOK();
        assert.equal(status().props.description, "Restarting…");
        assert.equal(button(fixture.render(), "Restart Watchdog").props.disabled, true);

        // A poll that runs mid-restart sees the watchdog down but must not replace Restarting….
        fixture.effects[1]()(); // runs one poll now; the returned cleanup stops its interval
        await settle();
        assert.equal(status().props.description, "Restarting…");

        state.watchdog = true;
        finish();
        await restarting;
        assert.equal(status().props.description, "Running");

        state.watchdog = false;
        await state.modals[0].props.onOK();
        assert.equal(status().props.description, "Not running");

        // A failed check is not proof that the watchdog stopped.
        state.watchdog = new Error("backend unavailable");
        await state.modals[0].props.onOK();
        assert.equal(status().props.description, "Unavailable");
    } finally {
        stopPolling();
    }
});

test("SettingsPage shows setup guidance without status, lists or Web UI before setup", async () => {
    const {fixture} = await loadedSettingsPage({}, {...SETTINGS, is_setup: false});
    const tree = fixture.render();
    assert.ok(find(tree, (node) => node.props.label === "Syncthing is not set up"));
    assert.ok(button(tree, "Run Setup"));
    assert.equal(find(tree, (node) => node.props.label === "Web UI"), undefined);
    assert.equal(find(tree, (node) => node.type === "FolderRows"), undefined);
    assert.equal(find(tree, (node) => node.type === "DeviceRows"), undefined);
});

test("SettingsPage shows running controls and folder and device rows", async () => {
    state.syncthing = "running";
    const {fixture} = await loadedSettingsPage();
    const stopPolling = fixture.effects[1]();
    try {
        await settle();
        const tree = fixture.render();
        assert.ok(!button(tree, "Stop").props.disabled);
        assert.equal(button(tree, "Open").props.disabled, false);
        assert.ok(find(tree, (node) => node.type === "FolderRows"));
        assert.ok(find(tree, (node) => node.type === "DeviceRows"));
        assert.ok(subHeader(tree, "Startup"));
    } finally {
        stopPolling();
    }
});

test("SettingsPage shows Start and list guidance while Syncthing is stopped", async () => {
    state.syncthing = "stopped";
    const {fixture} = await loadedSettingsPage();
    const stopPolling = fixture.effects[1]();
    try {
        await settle();
        const tree = fixture.render();
        assert.ok(!button(tree, "Start").props.disabled);
        assert.equal(button(tree, "Open").props.disabled, true);
        assert.ok(find(tree, (node) => node.props.label === "Start Syncthing to see folders."));
        assert.ok(find(tree, (node) => node.props.label === "Start Syncthing to see devices."));
    } finally {
        stopPolling();
    }
});

test("SettingsPage starts Syncthing, preserves Starting through a poll, then shows Running", async () => {
    state.syncthing = "stopped";
    let releaseWait;
    state.wait = new Promise((resolve) => { releaseWait = resolve; });
    const {fixture} = await loadedSettingsPage();
    const stopPolling = fixture.effects[1]();
    try {
        await settle();
        const start = button(fixture.render(), "Start").props.onClick();
        await settle();
        assert.ok(state.calls.findIndex(([call]) => call === "start") <
            state.calls.findIndex(([call]) => call === "waitUntilUp"));
        state.syncthing = "stopped";
        fixture.effects[1]()();
        await settle();
        assert.equal(find(fixture.render(), (node) => node.props.label === "Syncthing").props.description, "Starting");
        state.syncthing = "running";
        releaseWait();
        await start;
        assert.equal(find(fixture.render(), (node) => node.props.label === "Syncthing").props.description, "Running");
    } finally {
        stopPolling();
    }
});

test("SettingsPage displays watchdog Wait and updates it when Syncthing starts running", async () => {
    state.syncthing = "wait";
    const {fixture} = await loadedSettingsPage();
    const poll = fixture.effects[1];
    const stopPolling = poll();
    try {
        await settle();
        const status = () => find(fixture.render(), (node) => node.props.label === "Syncthing").props.description;
        assert.equal(status(), "Starting");
        state.syncthing = "running";
        const stopExtraPoll = poll();
        try {
            await settle();
        } finally {
            stopExtraPoll();
        }
        assert.equal(status(), "Running");
    } finally {
        stopPolling();
    }
});

test("SettingsPage shows Unavailable when the Syncthing state request fails", async () => {
    state.syncthing = new Error("backend unavailable");
    const {fixture} = await loadedSettingsPage();
    const stopPolling = fixture.effects[1]();
    try {
        await settle();
        assert.equal(find(fixture.render(), (node) => node.props.label === "Syncthing").props.description, "Unavailable");
    } finally {
        stopPolling();
    }
});

test("SettingsPage load failure keeps rows disabled and Try Again loads them", async () => {
    state.loadError = "backend down";
    const fixture = React.fixture(SettingsPage);
    fixture.render();
    fixture.effects[0]();
    await settle();
    let tree = fixture.render();
    assert.ok(find(tree, (node) => node.type === ui.Field && node.props.label === "Could not load settings"));
    assert.ok(rows(tree).every(([, disabled]) => disabled));

    state.loadError = undefined;
    state.settingsJson = JSON.stringify(SETTINGS);
    button(tree, "Try Again").props.onClick();
    await settle();
    tree = fixture.render();
    assert.equal(find(tree, (node) => node.props.label === "Could not load settings"), undefined);
    assert.equal(Object.fromEntries(rows(tree)).port, false);
});

test("SetupRouter carries returnRoute in extraProps to the final production FinishPage", async () => {
    const wizard = element(SetupRouter({returnRoute: NATIVE_SETTINGS_ROUTE}), "Wizard").props;
    assert.equal(wizard.pages.at(-1).content, FinishPage);
    const finish = await finishFixture(wizard.extraProps);
    const timers = captureTimers(() => action(finish.render())());
    assert.deepEqual(state.navigation, [["navigate", NATIVE_SETTINGS_ROUTE, true, true]]);
    assert.deepEqual(timers, []);

    const fallback = element(SetupRouter({}), "Wizard").props;
    assert.equal(fallback.extraProps.returnRoute, undefined);
});

test("FinishPage awaits saving is_setup, then reloadSettings, before showing completion", async () => {
    let saved, reloaded;
    state.save = new Promise((resolve) => { saved = resolve; });
    state.reload = new Promise((resolve) => { reloaded = resolve; });
    const fixture = React.fixture(FinishPage);
    element(fixture.render(), "Loader");
    fixture.effects[0]();
    assert.deepEqual(state.calls, [["setSetting", "is_setup", true]]);
    element(fixture.render(), "Loader");

    saved();
    await settle();
    assert.deepEqual(state.calls, [["setSetting", "is_setup", true], ["reloadSettings"]]);
    element(fixture.render(), "Loader");

    reloaded();
    await settle();
    element(fixture.render(), ui.DialogButton);
    assert.equal(fixture.effects.length, 1);
});

test("fallback FinishPage navigates back and opens the Decky QAM only after 100ms", async () => {
    const fixture = await finishFixture();
    const timers = captureTimers(() => action(fixture.render())());
    assert.deepEqual(state.navigation, [["back"]]);
    assert.equal(timers.length, 1);
    assert.equal(timers[0].delay, 100);
    timers[0].callback();
    assert.deepEqual(state.navigation, [["back"], ["qam", ui.QuickAccessTab.Decky]]);
});
