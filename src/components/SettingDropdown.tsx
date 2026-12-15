import {Dropdown, Field, SingleDropdownOption} from '@decky/ui';
import {FunctionComponent, ReactNode} from 'react';

type OptionValue = string | { label: string; description: string; };

interface SettingDropdownProps {
    label: string;
    options: Record<string, OptionValue>;
    setting: string;
    value: any;
    onChange: (setting: string, value: string) => void;
    description?: string;
    disabled?: boolean;
    // Dropdown in the fixed right-hand column, as on native Settings pages.
    inline?: boolean;
}

const SettingDropdown: FunctionComponent<SettingDropdownProps> = ({label, options, value, setting, onChange, description, disabled, inline}) => {
    const labelFn = (option: OptionValue): string => {
        if (typeof option == "string") {
            return option;
        } else {
            return option.label;
        }
    }

    const labelDescFn = (option: OptionValue): ReactNode => {
        if (typeof option == "string") {
            return option;
        } else {
            return (
                <div>
                    {option.label}
                    <br />
                    <span className={"syncthing-details"}>
                        {option.description}
                    </span>
                </div>
            );
        }
    }

    const onChangeInner = (value: SingleDropdownOption) => onChange(setting, value.data);
    const optionsArr = [];
    const optionsObjArr: SingleDropdownOption[] = [];
    for (const option in options) {
        optionsArr.push(option);
        optionsObjArr.push({label: labelDescFn(options[option]), data: option})
    }

    const dropdown = (
        <Dropdown
            rgOptions={optionsObjArr}
            selectedOption={optionsArr.indexOf(value)}
            onChange={onChangeInner}
            menuLabel={label}
            strDefaultLabel={value in options ? labelFn(options[value]) : undefined}
            focusable={true}
            disabled={disabled}
        />
    );

    if (inline) {
        return (
            <Field label={label} description={description} disabled={disabled} childrenContainerWidth="fixed">
                {dropdown}
            </Field>
        );
    }
    return <Field label={label} description={dropdown} disabled={disabled}/>;
};

export default SettingDropdown;
