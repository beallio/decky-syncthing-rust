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
