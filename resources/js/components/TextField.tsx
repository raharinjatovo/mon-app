interface Props {
    label: string;
    name: string;
    type?: string;
    autoComplete?: string;
    error?: string;
}

export default function TextField({ label, name, type = 'text', autoComplete, error }: Props) {
    return (
        <label className="flex flex-col gap-1 text-sm">
            <span>{label}</span>
            <input
                name={name}
                type={type}
                autoComplete={autoComplete}
                required
                className="rounded-md border border-[#e3e3e0] bg-transparent px-3 py-2 outline-none focus:border-[#1b1b18] dark:border-[#3E3E3A] dark:focus:border-[#EDEDEC]"
            />
            {error && <span className="text-red-600">{error}</span>}
        </label>
    );
}
