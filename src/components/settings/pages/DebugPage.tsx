import {
    DialogBody, DialogButton,
    DialogControlsSection,
    DialogControlsSectionHeader,
    Field,
} from "@decky/ui";
import {FC} from "react";
import WithSuspense from "../../WithSuspense";
import {restartWatchdog} from "../../../api/PluginApi";
import {FaBomb} from "react-icons/fa";

export const DebugPage: FC = () => {

    const restartSyncthing = async () => {
        try {
            await restartWatchdog();
            console.info(`Decky Syncthing: restarted watchdog.`);
        } catch (err) {
            console.error(`Decky Syncthing: failed restarting watchdog: ${err}`);
        }
    };

    return (
        <WithSuspense>
            <DialogBody>
                <DialogControlsSection>
                    <DialogControlsSectionHeader>Debug</DialogControlsSectionHeader>
                    <Field label="Restart Watchdog" description="This restarts the watchdog process that monitors and controls Syncthing. It also stops all running Syncthing processes.">
                        <DialogButton onClick={() => restartSyncthing()}><FaBomb/></DialogButton>
                    </Field>
                </DialogControlsSection>
            </DialogBody>
        </WithSuspense>
    )

};