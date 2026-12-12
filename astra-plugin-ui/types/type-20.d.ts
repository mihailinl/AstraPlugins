// SPDX-License-Identifier: MPL-2.0
// Copyright (C) 2026 Minice

export interface RadioOption<T extends string> {
    value: T;
    label: React.ReactNode;
    description?: React.ReactNode;
    disabled?: boolean;
    aside?: React.ReactNode;
}
export interface RadioGroupProps<T extends string> {
    value: T;
    onChange: (value: T) => void;
    options: RadioOption<T>[];
    name: string;
    ariaLabel?: string;
    className?: string;
}
export declare function RadioGroup<T extends string>({ value, onChange, options, name, ariaLabel, className, }: RadioGroupProps<T>): import("react/jsx-runtime").JSX.Element;
