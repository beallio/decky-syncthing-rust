import {useEffect, useMemo, useState, FC} from "react";
import {
    DialogButton,
    Field,
    Focusable,
    Navigation,
    PanelSection,
    PanelSectionRow,
    Router,
    sleep,
} from "@decky/ui";
import {FaGlobe, FaPowerOff, FaSyncAlt, FaWrench} from "react-icons/fa";
import {SyncthingState} from "./SyncthingState";
import {Settings} from "../Settings";
import {FolderPanel} from "./FolderPanel";
import {DevicesPanel} from "./DevicesPanel";
import {SyncthingProcessState, WATCHDOG_PROXY_URL} from "../consts";
import {getSettingsJson} from "../api/PluginApi";
import {WatchdogApi} from "../api/WatchdogApi";
import {SyncthingApi} from "../api/SyncthingApi";
import {Loader} from "./Loader";
import style from "../style.css";
import {WelcomePanel} from "./WelcomePanel";

const MAX_TRIES = 150;

export const QuickAccess: FC = () => {
    const [state, setState] = useState<SyncthingProcessState | string>(SyncthingProcessState.Unknown);
    const [settings, setSettings] = useState<Settings | null>(null);
    const [loading, setLoading] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const reloadState = async (updateLoading = true) => {
        console.info(`Decky Syncthing: loading context.`);
        if (updateLoading) {
            setLoading(true);
        }
        setState(SyncthingProcessState.Unknown);
        setSettings(null);
        let watchdogApi = new WatchdogApi();
        try {
            const [newState, settingsJson] = await Promise.all([
                watchdogApi.getState(),
                getSettingsJson(),
            ]);
            console.info(`Decky Syncthing: loaded state: ${newState}.`);
            console.info(`Decky Syncthing: loaded settings.`);
            setState(newState);
            setSettings(JSON.parse(settingsJson));
            setError(null);
        } catch (err) {
            console.error(`Decky Syncthing: failed loading state: ${err}`);
            setError(`${err}`);
        }
        if (updateLoading) {
            setLoading(false);
        }
        return state;
    };

    const toggleSyncthing = async () => {
        console.error(`Decky Syncthing: toggling`);
        if (!loading) {
            setLoading(true);
            try {
                const watchdogApi = new WatchdogApi();
                switch (state) {
                    case SyncthingProcessState.Running:
                    case SyncthingProcessState.Wait:
                        console.error(`Decky Syncthing: stopping...`);
                        await watchdogApi.stop();
                        await sleep(100);
                        console.error(`Decky Syncthing: reloading state...`);
                        await reloadState(false);
                        break;
                    default:
                        console.error(`Decky Syncthing: starting...`);
                        await watchdogApi.start();
                        setState(SyncthingProcessState.Wait);
                        await sleep(100);
                        let i = 0;
                        while (!(await watchdogApi.checkIfUp())) {
                            console.error(`Decky Syncthing: still waiting...`);
                            if (i++ >= MAX_TRIES) {
                                // noinspection ExceptionCaughtLocallyJS
                                throw new Error("Timeout.");
                            }
                            await sleep(200);
                        }
                        console.error(`Decky Syncthing: reloading state...`);
                        await reloadState(false);
                        break;
                }
            } catch (err) {
                console.error(`Decky Syncthing: failed starting/stopping: ${err}`);
                setState(SyncthingProcessState.Unknown);
                setError(`${err}`);
            }
            setLoading(false);
        }
    }

    useEffect(() => {
        reloadState();
    }, []);

    const api = useMemo(
        () => (settings != null ? new SyncthingApi(settings.api_key) : null),
        [settings?.api_key]
    );

    if (loading) {
        return (
            <Loader fullScreen={true}/>
        )
    }

    if (settings != null && settings.is_setup !== true) {
        return (<>
            <style>{style}</style>
            <WelcomePanel onReload={reloadState} isUpdate={settings.is_setup !== false}/>
        </>);
    }

    if (settings == null) {
        if (error != null) {
            return (
                <>
                    <style>{style}</style>
                    <PanelSection title="Error">
                        <PanelSectionRow>{error}</PanelSectionRow>
                        <PanelSectionRow>
                            <DialogButton onClick={() => reloadState()}>
                                Retry
                            </DialogButton>
                        </PanelSectionRow>
                    </PanelSection>
                </>
            );
        }
        return (
            <Loader fullScreen={true}/>
        );
    }

    return (
        <>
            <style>{style}</style>
            <PanelSection>
                <PanelSectionRow>
                    <Focusable flow-children="horizontal"
                               style={{display: "flex", padding: 0, gap: "8px"}}>
                        <DialogButton
                            style={{minWidth: 0, width: "15%", height: "28px", padding: "6px"}}
                            onClick={() => reloadState()}
                        >
                            <FaSyncAlt/>
                        </DialogButton>
                        <DialogButton
                            style={{minWidth: 0, width: "15%", height: "28px", padding: "6px"}}
                            onClick={() => {
                                Router.CloseSideMenus();
                                Router.Navigate("/decky-syncthing-rust/settings");
                            }}
                        >
                            <FaWrench/>
                        </DialogButton>
                        <DialogButton
                            style={{minWidth: 0, width: "15%", height: "28px", padding: "6px"}}
                            onClick={() => {
                                Router.CloseSideMenus();
                                console.info(`Decky Syncthing: opening ${WATCHDOG_PROXY_URL}`);
                                Navigation.NavigateToExternalWeb(WATCHDOG_PROXY_URL);
                            }}
                        >
                            <FaGlobe/>
                        </DialogButton>
                        <DialogButton
                            style={{minWidth: 0, width: "15%", height: "28px", padding: "6px"}}
                            onClick={() => toggleSyncthing()}
                        >
                            <FaPowerOff/>
                        </DialogButton>
                    </Focusable>
                </PanelSectionRow>
                <PanelSectionRow>
                    <Field label={<SyncthingState state={state} hasError={error != null}/>}/>
                </PanelSectionRow>
            </PanelSection>
            {error != null && (
                <>
                    <PanelSection title="Error">
                        <PanelSectionRow>
                            {error}
                        </PanelSectionRow>
                    </PanelSection>
                </>
            )}
            {state == SyncthingProcessState.Running && api != null && (
                <>
                    <PanelSection title="Folders">
                        <FolderPanel api={api}/>
                    </PanelSection>
                    <PanelSection title="Devices">
                        <DevicesPanel api={api}/>
                    </PanelSection>
                </>
            )}
        </>
    );
}
