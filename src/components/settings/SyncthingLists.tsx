import {FC} from "react";
import {Field, showModal} from "@decky/ui";
import {
    Device,
    DeviceStatus,
    deviceStatus,
    folderStatus,
    Folders,
    StConnections,
    SyncthingApi
} from "../../api/SyncthingApi";
import {
    useConnections,
    useDeviceCompletions,
    useDevices,
    useFolders
} from "../../api/SyncthingReactHooks";
import {deviceStatusText, deviceStatusTone, folderStatusText, folderStatusTone} from "../../statusText";
import {FolderStatusIcon} from "../FolderStatusIcon";
import {Identicon} from "../Identicon";
import {DeviceDetailsModal} from "../detail/DeviceDetailsModal";
import {FolderDetailsModal} from "../detail/FolderDetailsModal";
import {ThisDeviceDetailsModal} from "../detail/ThisDeviceDetailsModal";

export const FolderRows: FC<{api: SyncthingApi; refreshToken: number}> = ({api, refreshToken}) => {
    const [loading, error, folders] = useFolders(api, undefined, refreshToken);

    if (folders == null && error) {
        return <Field label="Could not load folders" description={String(error)} childrenContainerWidth="fixed"/>;
    }
    if (loading && folders == null) {
        return <Field label="Loading…"/>;
    }

    const rows = Object.values(folders ?? {}).filter(folder => folder.id != null);
    if (rows.length === 0) {
        return <Field label="No folders"/>;
    }

    return <>{rows.map(folder => {
        const open = () => showModal(<FolderDetailsModal api={api} id={folder.id!}/>);
        const status = folderStatus(folder);
        return (
            <Field key={folder.id} focusable={true}
                   className={`syncthing-list-row syncthing-tone-${folderStatusTone(status)}`}
                   icon={<FolderStatusIcon folderStatus={status}/>}
                   label={folder.label ?? folder.id} onActivate={open} onClick={open}>
                <span className="syncthing-list-status">{folderStatusText(status)}</span>
            </Field>
        );
    })}</>;
};

export const DeviceRows: FC<{api: SyncthingApi; refreshToken: number}> = ({api, refreshToken}) => {
    const [loadingDevices, errorDevices, myDevice, devices] = useDevices(api, undefined, refreshToken);
    const [loadingFolders, errorFolders, folders] = useFolders(api, undefined, refreshToken);
    const [loadingConnections, errorConnections, connections] = useConnections(api, refreshToken);

    const error = errorDevices ?? errorFolders ?? errorConnections;
    if ((devices == null || folders == null || connections == null) && error) {
        return <Field label="Could not load devices" description={String(error)} childrenContainerWidth="fixed"/>;
    }
    if ((loadingDevices || loadingFolders || loadingConnections) && (devices == null || folders == null || connections == null)) {
        return <Field label="Loading…"/>;
    }

    const deviceRows = Object.values(devices ?? {}).filter(device => device.deviceID != null);
    if (deviceRows.length === 0) {
        return <Field label="No devices"/>;
    }

    const deviceNames: Record<string, string> = {};
    for (const device of deviceRows) {
        if (device.name) {
            deviceNames[device.deviceID!] = device.name;
        }
    }

    return <>
        {myDevice && devices?.[myDevice] && (
            <Field key={myDevice} focusable={true} className="syncthing-list-row"
                   icon={<Identicon ident={myDevice}/>}
                   label={devices[myDevice].name ?? myDevice}
                   onActivate={() => showModal(<ThisDeviceDetailsModal id={myDevice} api={api}/>)}
                   onClick={() => showModal(<ThisDeviceDetailsModal id={myDevice} api={api}/>)}>
                <span className="syncthing-list-status">This Device</span>
            </Field>
        )}
        {deviceRows.filter(device => device.deviceID !== myDevice).map(device => (
            <DeviceRow key={device.deviceID} api={api} device={device} folders={folders!}
                       connections={connections!} refreshToken={refreshToken} deviceNames={deviceNames}/>
        ))}
    </>;
};

const DeviceRow: FC<{
    api: SyncthingApi;
    device: Device;
    folders: Folders;
    connections: StConnections;
    refreshToken: number;
    deviceNames: Record<string, string>;
}> = ({api, device, folders, connections, refreshToken, deviceNames}) => {
    const [, , completions] = useDeviceCompletions(api, folders, device.deviceID!, refreshToken);
    const status = completions == null ? null : deviceStatus(device, folders, connections, completions);
    const dimmed = status === DeviceStatus.Disconnected || status === DeviceStatus.DisconnectedInactive || status === DeviceStatus.Paused;
    const open = () => showModal(<DeviceDetailsModal api={api} id={device.deviceID!} deviceNames={deviceNames}/>);

    return (
        <Field focusable={true}
               className={`syncthing-list-row${status != null ? ` syncthing-tone-${deviceStatusTone(status)}` : ""}${dimmed ? " syncthing-list-dimmed" : ""}`}
               icon={<Identicon ident={device.deviceID!}/>}
               label={device.name ?? device.deviceID} onActivate={open} onClick={open}>
            {status != null && (
                <span className="syncthing-list-status">{deviceStatusText(status)}</span>
            )}
        </Field>
    );
};
