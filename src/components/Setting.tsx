import {Field, TextField, Toggle} from '@decky/ui';
import {ChangeEventHandler, FunctionComponent} from 'react';

interface SettingProps {
    type: string;
    label: string;
    setting: string;
    description?: string;
    disabled?: boolean;
    // Text input in the fixed right-hand column, as on native Settings pages.
    inline?: boolean;
    value: any;
    onChange: (setting: string, value: string) => void;
}

const Setting: FunctionComponent<SettingProps> = ({type, label, setting, value, description, disabled, inline, onChange}) => {
    const onChangeInner = (value: any) => onChange(setting, value);
    const onChangeTextFieldInner: ChangeEventHandler<HTMLInputElement> = (e) => onChangeInner(e.target.value);

    if (inline && type !== "bool") {
        return (
            <Field label={label} description={description} disabled={disabled} childrenContainerWidth="fixed">
                <TextField
                    value={value}
                    disabled={disabled}
                    bIsPassword={type === "password"}
                    // @ts-ignore
                    type={type === "password" ? "password" : undefined}
                    mustBeNumeric={type === "int"}
                    rangeMin={type === "int" ? 1 : undefined}
                    onChange={onChangeTextFieldInner}
                />
            </Field>
        );
    }

    switch (type) {
        case "password":
            return (
                <Field label={label} description={(
                    <TextField
                        value={value}
                        bIsPassword={true}
                        // @ts-ignore
                        type={"password"}
                        onChange={onChangeTextFieldInner}
                        description={description}
                    />
                )} />
            );
        case "bool":
            return (
                <Field label={label} description={description} disabled={disabled}>
                    <Toggle
                        value={value}
                        disabled={disabled}
                        onChange={onChangeInner}
                    />
                </Field>
            );
        case "int":
            return (
                <Field label={label}>
                    <TextField
                        value={value}
                        rangeMin={1}
                        mustBeNumeric={true}
                        onChange={onChangeTextFieldInner}
                        style={{ minWidth: '80px' }}
                        description={description}
                    />
                </Field>
            );
        case "str":
        default:
            return (
                <Field label={label} description={(
                    <TextField
                        value={value}
                        onChange={onChangeTextFieldInner}
                        description={description}
                    />
                )} />
            );
    }
};

export default Setting;