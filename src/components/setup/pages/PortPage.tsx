import {DialogBody, DialogButton, DialogControlsSection} from '@decky/ui';
import {FunctionComponent, ReactNode, useEffect, useState} from 'react';
import {SetupPageProps} from "../SetupRouter";
import {CheckError, WatchdogApi} from "../../../api/WatchdogApi";
import {Loader} from "../../Loader";
import {setSetting} from "../../../api/PluginApi";
import {GenericWizardError} from "../util/GenericWizardError";
import Setting from "../../Setting";
import {Settings} from "../../../Settings";
import {loadSettingsForWizardPage} from "../util/loadSettingsForWizardPage";

const PortPage: FunctionComponent<SetupPageProps> = ({nextPage, backPage, setBackNavAllowed}) => {
    const [error, setError] = useState<CheckError | true | null>(null);
    const [loading, setLoading] = useState(true);
    const [portInput, setPortInput] = useState("8384");
    setBackNavAllowed(false);

    const setAndContinue = async (port: number) => {
        await setSetting("port", port);
        // Progress to next page
        nextPage({});
    };

    useEffect(() => {
        if (error != null) {
            setLoading(true);
            loadSettingsForWizardPage((loaded: Settings | null) => {
                if (loaded?.port != null && Number.isInteger(loaded.port) && loaded.port > 0) {
                    setPortInput(String(loaded.port));
                }
            }, setLoading);
        }
    }, [error]);

    useEffect(() => {
        (async () => {
            const watchdogApi = new WatchdogApi();
            try {
                let response = await watchdogApi.checkScanPort();
                if ("error" in response) {
                    setError({"error": response.error});
                } else if (response.port != null) {
                    setAndContinue(response.port);
                } else {
                    setError(true);
                }
            } catch (err) {
                setError({"error": `${err}`});
            }
        })();
    }, []);

    let body: ReactNode;
    if (error === true) {
        setBackNavAllowed(true);

        const trimmedPort = portInput.trim();
        const parsedPort = /^\d+$/.test(trimmedPort) ? Number.parseInt(trimmedPort, 10) : NaN;
        const isValidPort = Number.isInteger(parsedPort) && parsedPort >= 1 && parsedPort <= 65535;

        const onChange = (_setting: string, value: any) => {
            setPortInput(String(value ?? ""));
        };

        if (loading) {
            body = <Loader fullScreen={true}/>;
        } else {
            body = (
                <DialogBody>
                    <DialogControlsSection>
                        <p>
                            The port of Syncthing could not be detected. Please enter the web UI port that
                            Syncthing listens under.
                        </p>
                    </DialogControlsSection>
                    <DialogControlsSection>
                        <Setting type="int" label="Syncthing Port" setting="port" value={portInput}
                                 description={isValidPort ? undefined : "Enter a port number between 1 and 65535."}
                                 onChange={onChange}/>
                    </DialogControlsSection>
                    <DialogControlsSection>
                        <DialogButton disabled={!isValidPort} onClick={() => {
                            if (!isValidPort) {
                                return;
                            }
                            setLoading(true);
                            setAndContinue(parsedPort);
                        }}>
                            Continue
                        </DialogButton>
                    </DialogControlsSection>
                </DialogBody>
            );
        }
    } else if (error) {
        setBackNavAllowed(true);
        body = <GenericWizardError error={error} backPage={backPage}/>;
    } else  {
        body = <Loader fullScreen={true}/>;
    }

    return <DialogBody>{body}</DialogBody>;
};

export default PortPage;