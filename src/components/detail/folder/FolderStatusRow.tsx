import {FC} from "react";
import {Field} from "@decky/ui";
import {
    folderStatus,
    Folder
} from "../../../api/SyncthingApi";
import {FolderStatusIcon} from "../../FolderStatusIcon";
import {folderStatusText} from "../../../statusText";

export interface FolderStatusRowProps {
    folder: Folder;
}

export const FolderStatusRow: FC<FolderStatusRowProps> = ({folder}) => {
    const status = folderStatus(folder);

    const text = folderStatusText(status);

    return (
        <Field focusable={true} label="Folder Status" icon={
            <FolderStatusIcon folderStatus={status}/>
        }>
            {text}
        </Field>
    )
}
