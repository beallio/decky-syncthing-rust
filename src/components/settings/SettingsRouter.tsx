import {
    SidebarNavigation,
} from "@decky/ui";
import {FC} from "react";
import WithSuspense from "../WithSuspense";
import {FaBug, FaWrench} from "react-icons/fa";
import {SettingsPage} from "./pages/SettingsPage";
import {FaWandMagic} from "react-icons/fa6";
import {DebugPage} from "./pages/DebugPage";
import {SetupPage} from "./pages/SetupPage";

export const SettingsRouter: FC = () => {
    const pages = [
        {
            title: "Setup",
            content: (
                <SetupPage/>
            ),
            route: '/decky-syncthing-rust/settings/setup',
            icon: <FaWandMagic/>,
        },
        {
            title: "Settings",
            content: (
                <SettingsPage/>
            ),
            route: '/decky-syncthing-rust/settings/general',
            icon: <FaWrench/>,
        },
        {
            title: "Debug",
            content: (
                <DebugPage/>
            ),
            route: '/decky-syncthing-rust/settings/debug',
            icon: <FaBug/>,
        },
    ];

    return (
        <WithSuspense route={true}>
            <SidebarNavigation pages={pages}/>
        </WithSuspense>
    )

};