import { useId } from "react";

import type { Profile } from "./core";
import { texts } from "./i18n/pt-BR";

export type Profiles = { list: Profile[]; selected: string };

type Props = {
  profiles: Profiles;
  disabled: boolean;
  onChange: (id: string) => void;
};

/** A escolha do Perfil, discreta, no rodapé. */
export function ProfileSelect({ profiles, disabled, onChange }: Props) {
  const id = useId();
  const current = profiles.list.find((profile) => profile.id === profiles.selected);

  return (
    <div className="flex min-w-0 flex-col gap-1">
      <div className="flex items-center gap-2">
        <label htmlFor={id} className="text-sm font-medium">
          {texts.profile}
        </label>
        {current && !current.tested && (
          <span
            title={texts.untestedHint}
            className="rounded-full border border-line px-2 text-xs text-muted"
          >
            {texts.untested}
          </span>
        )}
      </div>
      <select
        id={id}
        className="max-w-full cursor-pointer rounded-md border border-line bg-raised px-3 py-2 text-sm text-ink hover:border-muted disabled:cursor-default disabled:opacity-50"
        value={profiles.selected}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
      >
        {profiles.list.map((profile) => (
          <option key={profile.id} value={profile.id}>
            {profile.tested ? profile.name : `${profile.name} · ${texts.untested}`}
          </option>
        ))}
      </select>
    </div>
  );
}
