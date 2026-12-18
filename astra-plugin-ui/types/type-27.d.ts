// SPDX-License-Identifier: MPL-2.0
// Copyright (C) 2026 Minice

export interface SliderEntry {
    toText: (value: number) => string;
    fromText: (text: string) => number | null;
    label: string;
    suffix?: string;
}
export interface SliderProps {
    value: number;
    onChange: (value: number) => void;
    min?: number;
    max?: number;
    step?: number;
    showValue?: boolean;
    disabled?: boolean;
    id?: string;
    className?: string;
    formatValue?: (value: number) => string;
    marks?: boolean;
    orientation?: "horizontal" | "vertical";
    "aria-label"?: string;
    "aria-valuetext"?: string;
    entry?: SliderEntry;
}
export declare function Slider({ value, onChange, min, max, step, showValue, disabled, id, className, formatValue, marks, orientation, "aria-label": ariaLabel, "aria-valuetext": ariaValueText, entry, }: SliderProps): import("react/jsx-runtime").JSX.Element;
