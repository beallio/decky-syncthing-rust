import { definePlugin, routerHook } from "@decky/api";
import { staticClasses } from "@decky/ui";
import {SettingsRouter} from "./components/settings/SettingsRouter";
import {QuickAccess} from "./components/QuickAccess";
import {SyncthingIcon} from "./components/SyncthingIcon";
import {SetupRouter} from "./components/setup/SetupRouter";

export default definePlugin(() => {
    console.info(`Decky Syncthing: loading`);
    routerHook.addRoute(
        "/decky-syncthing-rust/settings",
        () => (
            <SettingsRouter/>
        )
    );
    routerHook.addRoute(
        "/decky-syncthing-rust/setup",
        () => (
            <SetupRouter/>
        )
    );

    return {
        name: "Syncthing (Rust)",
        title: <div className={staticClasses.Title}>Syncthing</div>,
        content: <QuickAccess/>,
        icon: <SyncthingIcon/>,
        onDismount() {
            routerHook.removeRoute("/decky-syncthing-rust/settings");
            routerHook.removeRoute("/decky-syncthing-rust/setup");
        },
    };
});
