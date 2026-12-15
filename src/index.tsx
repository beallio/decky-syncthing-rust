import { definePlugin, routerHook } from "@decky/api";
import { ErrorBoundary } from "@decky/ui";
import {SyncthingIcon} from "./components/SyncthingIcon";
import {SetupRouter} from "./components/setup/SetupRouter";
import {SettingsPage} from "./components/settings/pages/SettingsPage";
import {installNativeSettings} from "./nativeSettings";
import {NATIVE_SETTINGS_ROUTE, NATIVE_SETUP_ROUTE} from "./consts";

export default definePlugin(() => {
    console.info(`Decky Syncthing: loading`);
    routerHook.addRoute(
        NATIVE_SETUP_ROUTE,
        () => (
            <SetupRouter/>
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
                    <SettingsPage/>
                </ErrorBoundary>
            ),
        })
        : undefined;
    if (!disposeNativeSettings) {
        console.error(`Decky Syncthing: this Steam or Decky Loader version cannot show the Settings page.`);
    }

    // No content: Decky lists only plugins with content in the Quick Access menu; the Settings page is the only UI.
    return {
        name: "Syncthing (Rust)",
        icon: <SyncthingIcon/>,
        onDismount() {
            disposeNativeSettings?.();
            routerHook.removeRoute(NATIVE_SETUP_ROUTE);
        },
    };
});
