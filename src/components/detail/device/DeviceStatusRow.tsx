import {FC} from "react";
import {Field} from "@decky/ui";
import {Device, DeviceCompletion, deviceStatus, Folders, StConnections} from "../../../api/SyncthingApi";
import {DeviceStatusIcon} from "../../DeviceStatusIcon";
import {deviceStatusText} from "../../../statusText";

export interface DeviceStatusRowProps {
    device: Device;
    folders: Folders;
    connections: StConnections;
    completions: DeviceCompletion;
}

export const DeviceStatusRow: FC<DeviceStatusRowProps> = ({device, folders, connections, completions}) => {
    const status = deviceStatus(device, folders, connections, completions);

    const text = deviceStatusText(status);

    return (
        <Field focusable={true} label="Device Status" icon={
            <DeviceStatusIcon deviceStatus={status}/>
        }>
            {text}
        </Field>
    )
}
