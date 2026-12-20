import { expect, it } from "vitest";

import ipc from "../../../../crates/stapes-ipc/src/lib.rs?raw";
import { PROTOCOL_VERSION } from "./protocol";

it("as telas e o motor falam a mesma versão", () => {
  const [, version] = /PROTOCOL_VERSION: u16 = (\d+);/.exec(ipc) ?? [];
  expect(Number(version)).toBe(PROTOCOL_VERSION);
});
