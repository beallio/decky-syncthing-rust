import {DeviceStatus, FolderStatus} from "./api/SyncthingApi";

export function folderStatusText(status: FolderStatus): string {
    switch (status) {
        case FolderStatus.CleanWaiting: return "Waiting to Clean";
        case FolderStatus.Cleaning: return "Cleaning Versions";
        case FolderStatus.FailedItems: return "Failed Items";
        case FolderStatus.Idle: return "Up to Date";
        case FolderStatus.LocalAdditions: return "Local Additions";
        case FolderStatus.LocalUnencrypted: return "Unexpected Items";
        case FolderStatus.OutOfSync: return "Out of Sync";
        case FolderStatus.Paused: return "Paused";
        case FolderStatus.ScanWaiting: return "Waiting to Scan";
        case FolderStatus.Scanning: return "Scanning";
        case FolderStatus.Stopped: return "Stopped";
        case FolderStatus.SyncPreparing: return "Preparing to Sync";
        case FolderStatus.SyncWaiting: return "Waiting to Sync";
        case FolderStatus.Syncing: return "Syncing";
        case FolderStatus.Unshared: return "Unshared";
        case FolderStatus.Unknown:
        default: return "Unknown";
    }
}

// Colour family of a status; the colours are in style.css (.syncthing-tone-*).
export type StatusTone = "good" | "busy" | "bad" | "neutral";

export function folderStatusTone(status: FolderStatus): StatusTone {
    switch (status) {
        case FolderStatus.Idle:
        case FolderStatus.LocalAdditions:
            return "good";
        case FolderStatus.Syncing:
        case FolderStatus.SyncPreparing:
        case FolderStatus.SyncWaiting:
        case FolderStatus.Scanning:
        case FolderStatus.ScanWaiting:
        case FolderStatus.Cleaning:
        case FolderStatus.CleanWaiting:
            return "busy";
        case FolderStatus.Error:
        case FolderStatus.FailedItems:
        case FolderStatus.OutOfSync:
        case FolderStatus.LocalUnencrypted:
            return "bad";
        default:
            return "neutral";
    }
}

export function deviceStatusTone(status: DeviceStatus): StatusTone {
    switch (status) {
        case DeviceStatus.InSync: return "good";
        case DeviceStatus.Syncing: return "busy";
        default: return "neutral";
    }
}

export function deviceStatusText(status: DeviceStatus): string {
    switch (status) {
        case DeviceStatus.Disconnected: return "Disconnected";
        case DeviceStatus.DisconnectedInactive: return "Disconnected (Inactive)";
        case DeviceStatus.InSync: return "Up to Date";
        case DeviceStatus.Paused: return "Paused";
        case DeviceStatus.Syncing: return "Syncing";
        case DeviceStatus.Unused: return "Unused";
        default: return "Unknown";
    }
}
