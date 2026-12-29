// The pictures of a lathe profile's two choices: what is cut, some faces or all of the part, and how the mill moves over picked faces.
// The bar lies along the picture; what is cut, and the mill's way, are in the accent.

import type { ReactNode } from "react";

const Frame = ({ children }: { children: ReactNode }) => (
  <svg viewBox="0 0 112 50" aria-hidden="true">
    {children}
  </svg>
);
const BAR = <rect className="pic-stock" x="4" y="9" width="104" height="32" rx="2" />;

export const LATHE_CUT_PICTURES = {
  faces: (
    <Frame>
      <path className="pic-stock" d="M4 9H36V41H4ZM76 9H108V41H76ZM36 11H76V19H36ZM36 31H76V39H36Z" />
      <path className="lathe-cut" d="M36 19H76V31H36Z" />
      <path className="pic-pointer" d="M58 24v15l4-3 3 6 3-1.500-3-6h5z" />
    </Frame>
  ),
  round: (
    <Frame>
      <path className="lathe-cut" d="M4 9H34V41H4ZM34 14H70V36H34ZM70 9H94Q108 12 108 25Q108 38 94 41H70Z" />
      <path className="lathe-turn-gap" d="M52 4C41 8 41 42 52 46" />
      <path className="lathe-turn" d="M52 4C41 8 41 42 52 46M52 46l-7-1M52 46l-3-6" />
    </Frame>
  ),
};

export const LATHE_MOVES_PICTURES = {
  along: (
    <Frame>
      {BAR}
      <path className="lathe-way" d="M12 17H100M12 25H100M12 33H100" />
    </Frame>
  ),
  round: (
    <Frame>
      {BAR}
      <path className="lathe-way" d="M12 15V35H26V15H40V35H54V15H68V35H82V15H98" />
    </Frame>
  ),
};
