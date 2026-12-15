import { definePlugin, routerHook } from "@decky/api";
import { ErrorBoundary, staticClasses } from "@decky/ui";
import {SettingsRouter} from "./components/settings/SettingsRouter";
import {QuickAccess} from "./components/QuickAccess";
import {SyncthingIcon} from "./components/SyncthingIcon";
import {SetupRouter} from "./components/setup/SetupRouter";
import {SettingsPage} from "./components/settings/pages/SettingsPage";
import {installNativeSettings} from "./nativeSettings";
import {NATIVE_SETTINGS_ROUTE, NATIVE_SETUP_ROUTE} from "./consts";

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
    routerHook.addRoute(
        NATIVE_SETUP_ROUTE,
        () => (
            <SetupRouter returnRoute={NATIVE_SETTINGS_ROUTE}/>
        )
    );

    const disposeNativeSettings = typeof ErrorBoundary === "function"
        ? installNativeSettings({
            title: "Syncthing",
            route: NATIVE_SETTINGS_ROUTE,
            visible: true,
            icon: (
                <div style={{
                    width: 20,
                    height: 20,
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    flexShrink: 0,
                }}>
                    <SyncthingIcon/>
                </div>
            ),
            content: (
                <ErrorBoundary>
                    <SettingsPage setupRoute={NATIVE_SETUP_ROUTE}/>
                </ErrorBoundary>
            ),
        })
        : undefined;

    return {
        name: "Syncthing (Rust)",
        title: <div className={staticClasses.Title}>Syncthing</div>,
        // Decky lists only plugins with content in the Quick Access menu; it is the fallback when the Settings row cannot be added.
        content: disposeNativeSettings ? undefined : <QuickAccess/>,
        icon: <SyncthingIcon/>,
        onDismount() {
            disposeNativeSettings?.();
            routerHook.removeRoute("/decky-syncthing-rust/settings");
            routerHook.removeRoute("/decky-syncthing-rust/setup");
            routerHook.removeRoute(NATIVE_SETUP_ROUTE);
        },
    };
});
