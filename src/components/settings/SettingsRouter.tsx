import {
    SidebarNavigation,
} from "@decky/ui";
import {FC} from "react";
import WithSuspense from "../WithSuspense";
import {FaWrench} from "react-icons/fa";
import {SettingsPage} from "./pages/SettingsPage";

// Fallback full-screen route, opened from the Quick Access menu.
export const SettingsRouter: FC = () => {
    const pages = [
        {
            title: "Syncthing",
            content: (
                <SettingsPage/>
            ),
            route: '/decky-syncthing-rust/settings/general',
            icon: <FaWrench/>,
        },
    ];

    return (
        <WithSuspense route={true}>
            <SidebarNavigation pages={pages}/>
        </WithSuspense>
    )

};
