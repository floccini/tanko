/** As classes dos botões, iguais em toda a tela. */
const button =
  "rounded-md px-4 py-2 text-sm font-medium cursor-pointer data-[disabled]:cursor-default data-[disabled]:opacity-50";
export const checkbox =
  "flex size-5 shrink-0 cursor-pointer items-center justify-center rounded border border-muted data-[checked]:border-accent data-[checked]:bg-accent data-[checked]:text-on-accent data-[indeterminate]:border-accent data-[indeterminate]:bg-accent data-[indeterminate]:text-on-accent";
export const primary = `${button} bg-accent text-on-accent hover:brightness-110`;
export const quiet = `${button} border border-line bg-raised hover:border-muted`;
