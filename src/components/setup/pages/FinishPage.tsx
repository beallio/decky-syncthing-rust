import {DialogBody, DialogButton, DialogControlsSection, Router} from '@decky/ui';
import {FunctionComponent, useEffect, useState} from 'react';
import {SetupPageProps} from "../SetupRouter";
import {FaCheckCircle} from "react-icons/fa";
import {Loader} from "../../Loader";
import {setSetting} from "../../../api/PluginApi";
import {WatchdogApi} from "../../../api/WatchdogApi";
import {NATIVE_SETTINGS_ROUTE} from "../../../consts";

const FinishPage: FunctionComponent<SetupPageProps> = () => {
    const [loading, setLoading] = useState(true);

    useEffect(() => {
        (async () => {
            await setSetting("is_setup", true);
            await (new WatchdogApi()).reloadSettings();
            setLoading(false);
        })();
    }, []);

    const finish = () => Router.Navigate(NATIVE_SETTINGS_ROUTE, true, true);

    if (loading) {
        return <Loader fullScreen={true}/>;
    }

    return (
        <DialogBody>
            <DialogControlsSection>
                <div style={{textAlign: "center"}}>
                    <FaCheckCircle size={"4em"}/>
                </div>
                <p style={{textAlign: "center"}}>
                    All done! You can now start using Syncthing!
                </p>
            </DialogControlsSection>
            <DialogControlsSection>
                <DialogButton onClick={finish}>
                    Get Started
                </DialogButton>
            </DialogControlsSection>
        </DialogBody>
    )
};

export default FinishPage;
