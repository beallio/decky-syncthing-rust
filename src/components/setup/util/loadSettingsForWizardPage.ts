import {Settings} from "../../../Settings";
import {getSettingsJson} from "../../../api/PluginApi";

export function loadSettingsForWizardPage(setSettings: (_: Settings | null) => any, setLoading: (_: boolean) => any) {
    const onLoad = async () => {
        try {
            const currentValResult = await getSettingsJson();
            console.info(`Decky Syncthing: loaded settings.`);
            setSettings(JSON.parse(currentValResult));
        } catch (err) {
            console.error(`Decky Syncthing: failed loading settings: ${err}`);
            setSettings(null);
        }
        setLoading(false);
    };
    onLoad();
}
