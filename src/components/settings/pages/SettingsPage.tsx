import {
    ConfirmModal,
    DialogBody,
    DialogButton,
    DialogControlsSection,
    Field,
    Router,
    showModal,
} from "@decky/ui";
import {FC, useEffect, useState} from "react";
import Setting from "../../Setting";
import SettingDropdown from "../../SettingDropdown";
import {Settings} from "../../../Settings";
import {getSettingsJson, isWatchdogRunning, restartWatchdog, setSetting} from "../../../api/PluginApi";
import {WatchdogApi} from "../../../api/WatchdogApi";

const AUTOSTART_OPTIONS = {no: "Disabled", boot: "At boot", gamescope: "In Game Mode"};
const AUTOSTART_DESCRIPTIONS: Record<string, string> = {
    no: "Syncthing does not start by itself.",
    boot: "Starts when the Steam Deck turns on.",
    gamescope: "Starts when Game Mode starts.",
};
const MODE_OPTIONS = {flatpak: "Flatpak", systemd: "Systemd user service", systemd_system: "Systemd system service"};
const WATCHDOG_STATUS = {
    checking: "Checking…", running: "Running", stopped: "Not running", restarting: "Restarting…", unavailable: "Unavailable",
};
const WATCHDOG_POLL_MS = 5000;
type WatchdogStatus = keyof typeof WATCHDOG_STATUS;

interface SettingsPageProps {
    setupRoute?: string;
}

// One page for every option: rows keep their place while loading and when the launch method changes.
// SettingsDialogSubHeader is Steam's own Settings section header class (DialogControlsSectionHeader is uppercase).
export const SettingsPage: FC<SettingsPageProps> = ({setupRoute = "/decky-syncthing-rust/setup"}) => {

    const [settings, setSettings] = useState<Settings | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [watchdog, setWatchdog] = useState<WatchdogStatus>("checking");

    // "Not running" only when the backend verified no watchdog process; a failed check is "Unavailable".
    const checkWatchdog = async (): Promise<WatchdogStatus> => {
        try {
            return await isWatchdogRunning() ? "running" : "stopped";
        } catch {
            return "unavailable";
        }
    };

    const load = async () => {
        setError(null);
        try {
            const currentValResult = await getSettingsJson();
            console.info(`Decky Syncthing: loaded settings.`);
            setSettings(JSON.parse(currentValResult));
        } catch (err) {
            console.error(`Decky Syncthing: failed loading settings: ${err}`);
            setError(`${err}`);
        }
    };

    useEffect(() => {
        load();
    }, []);

    useEffect(() => {
        // A poll result must not overwrite "Restarting…"; the restart flow sets the final status.
        const poll = async () => {
            const status = await checkWatchdog();
            setWatchdog((current) => current === "restarting" ? current : status);
        };
        poll();
        const timer = setInterval(poll, WATCHDOG_POLL_MS);
        return () => clearInterval(timer);
    }, []);

    const onChange = (setting: string, value: unknown) => {
        setSetting(setting, value).then(
            () => {
                console.info(`Decky Syncthing: set setting ${setting}`);
            },
            (err) => {
                console.error(`Decky Syncthing: FAILED setting ${setting}: ${err}`);
            }
        ).then(() => {
            (new WatchdogApi()).reloadSettings();
        });
        if (settings != null) {
            const newSettings: Settings = {...settings, [setting]: value}
            setSettings(newSettings);
        }
    };

    const runSetup = () => {
        Router.CloseSideMenus();
        Router.Navigate(setupRoute);
    };

    const restart = async () => {
        setWatchdog("restarting");
        try {
            await restartWatchdog();
            console.info(`Decky Syncthing: restarted watchdog.`);
        } catch (err) {
            console.error(`Decky Syncthing: failed restarting watchdog: ${err}`);
        }
        setWatchdog(await checkWatchdog());
    };

    const disabled = settings == null;
    const placeholder = error ? "Unavailable" : "Loading…";
    const usesService = settings?.mode === "systemd" || settings?.mode === "systemd_system";

    return (
        <DialogBody>
            <DialogControlsSection>
                {error && (
                    <Field label="Could not load settings" description={error} childrenContainerWidth="fixed">
                        <DialogButton onClick={load}>Try Again</DialogButton>
                    </Field>
                )}
                <SettingDropdown inline label="Start Syncthing" options={AUTOSTART_OPTIONS} setting="autostart"
                                 value={settings?.autostart} onChange={onChange} disabled={disabled}
                                 description={settings ? AUTOSTART_DESCRIPTIONS[settings.autostart] : placeholder}/>
                <Setting type="bool" label="Keep running in Desktop Mode" setting="keep_running_on_desktop"
                         value={settings?.keep_running_on_desktop ?? false} onChange={onChange} disabled={disabled}
                         description="Do not stop Syncthing when you switch to Desktop Mode."/>
            </DialogControlsSection>
            <DialogControlsSection>
                <div className="SettingsDialogSubHeader">Setup</div>
                <Field label="Setup wizard" description="Find Syncthing and set up the connection again."
                       childrenContainerWidth="fixed">
                    <DialogButton onClick={runSetup}>Run Setup</DialogButton>
                </Field>
            </DialogControlsSection>
            <DialogControlsSection>
                <div className="SettingsDialogSubHeader">Launch</div>
                <SettingDropdown inline label="Launch method" options={MODE_OPTIONS} setting="mode"
                                 value={settings?.mode} onChange={onChange} disabled={disabled}/>
                <Setting inline type="str" label="Flatpak ID" setting="flatpak_name"
                         value={settings?.flatpak_name ?? ""} onChange={onChange} disabled={disabled || usesService}
                         description="Used with Flatpak only."/>
                <Setting inline type="str" label="Syncthing binary" setting="flatpak_binary"
                         value={settings?.flatpak_binary ?? ""} onChange={onChange} disabled={disabled || usesService}
                         description="Used with Flatpak only."/>
                <Setting inline type="str" label="Systemd service name" setting="service_name"
                         value={settings?.service_name ?? ""} onChange={onChange} disabled={disabled || !usesService}
                         description="Used with a systemd service only."/>
            </DialogControlsSection>
            <DialogControlsSection>
                <div className="SettingsDialogSubHeader">Connection</div>
                <Setting inline type="int" label="Syncthing port" setting="port"
                         value={settings?.port ?? ""} onChange={onChange} disabled={disabled}/>
                <Setting inline type="password" label="API key" setting="api_key"
                         value={settings?.api_key ?? ""} onChange={onChange} disabled={disabled}/>
                <Setting inline type="str" label="Web UI username" setting="basic_auth_user"
                         value={settings?.basic_auth_user ?? ""} onChange={onChange} disabled={disabled}
                         description="Needed only if the Syncthing web UI uses a password."/>
                <Setting inline type="password" label="Web UI password" setting="basic_auth_pass"
                         value={settings?.basic_auth_pass ?? ""} onChange={onChange} disabled={disabled}/>
            </DialogControlsSection>
            <DialogControlsSection>
                <div className="SettingsDialogSubHeader">Advanced</div>
                <Field label="Watchdog" description={WATCHDOG_STATUS[watchdog]} childrenContainerWidth="fixed">
                    <DialogButton disabled={watchdog === "restarting"} onClick={() => showModal(
                        <ConfirmModal
                            strTitle="Restart watchdog?"
                            strDescription="This stops all running Syncthing processes, then restarts the watchdog that controls Syncthing."
                            strOKButtonText="Restart"
                            onOK={restart}
                        />
                    )}>Restart Watchdog</DialogButton>
                </Field>
            </DialogControlsSection>
        </DialogBody>
    );

};
