import { callable } from "@decky/api";
import {
    PLUGIN_API_GET_SETTINGS_JSON,
    PLUGIN_API_RESTART_WATCHDOG,
    PLUGIN_API_SET_SETTING,
    PLUGIN_API_WATCHDOG_RUNNING,
} from "../consts";

export const getSettingsJson = callable<[], string>(PLUGIN_API_GET_SETTINGS_JSON);
export const setSetting = callable<[setting: string, value: unknown], void>(PLUGIN_API_SET_SETTING);
export const restartWatchdog = callable<[], void>(PLUGIN_API_RESTART_WATCHDOG);
export const isWatchdogRunning = callable<[], boolean>(PLUGIN_API_WATCHDOG_RUNNING);
