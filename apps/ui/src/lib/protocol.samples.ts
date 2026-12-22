// Um exemplo de cada mensagem, escrito pelo teste `pages` de `crates/stapes-ipc`. Não mude à mão.

import type { ToEngine, ToUi } from "./protocol";

export const TO_UI: ToUi[] = [
  {"type":"hello","protocol":8,"engineVersion":"1.0.0"},
  {"type":"snapshot","referenceLufs":-20.0,"sessions":[{"id":1,"game":"steam:304390","title":"FOR HONOR","state":{"kind":"protecting"},"gainDb":-3.5,"adjustmentDb":0.0,"loudnessLufs":-17.5,"art":{"cover":"cover.jpg","banner":"banner.jpg","hero":null}},{"id":1,"game":"steam:304390","title":"FOR HONOR","state":{"kind":"measuring","heardSeconds":14,"neededSeconds":20},"gainDb":-3.5,"adjustmentDb":0.0,"loudnessLufs":null,"art":{"cover":"cover.jpg","banner":"banner.jpg","hero":null}},{"id":1,"game":"steam:304390","title":"FOR HONOR","state":{"kind":"ignored"},"gainDb":-3.5,"adjustmentDb":0.0,"loudnessLufs":null,"art":{"cover":"cover.jpg","banner":"banner.jpg","hero":null}}],"recent":[{"game":"steam:304390","title":"FOR HONOR","loudnessLufs":-12.0,"gainDb":-8.0,"lastSeenMs":1797000000000,"art":{"cover":"cover.jpg","banner":"banner.jpg","hero":null}},{"game":"steam:304390","title":"FOR HONOR","loudnessLufs":null,"gainDb":null,"lastSeenMs":1797000000000,"art":{"cover":"cover.jpg","banner":"banner.jpg","hero":null}}],"steamGames":12,"settings":{"referenceChosen":true,"blindShieldDb":-12.0,"launchNotice":true,"startWithWindows":false}},
  {"type":"meter","session":1,"inputLufs":-17.5,"outputLufs":-21.0},
  {"type":"showPanel"},
  {"type":"gameOpened","id":1,"game":"steam:304390","title":"FOR HONOR","state":{"kind":"measuring","heardSeconds":14,"neededSeconds":20},"gainDb":-3.5,"adjustmentDb":0.0,"loudnessLufs":null,"art":{"cover":"cover.jpg","banner":"banner.jpg","hero":null}},
  {"type":"library","games":[{"game":"steam:304390","title":"FOR HONOR","isGame":true,"ignored":false,"loudnessLufs":-12.0,"gainDb":-8.0,"adjustmentDb":0.0,"lastSeenMs":1797000000000,"art":{"cover":"cover.jpg","banner":"banner.jpg","hero":null}},{"game":"steam:304390","title":"FOR HONOR","isGame":true,"ignored":false,"loudnessLufs":null,"gainDb":null,"adjustmentDb":0.0,"lastSeenMs":null,"art":{"cover":"cover.jpg","banner":"banner.jpg","hero":null}}]},
];

export const TO_ENGINE: ToEngine[] = [
  {"type":"hello","protocol":8},
  {"type":"setReference","lufs":-20.0},
  {"type":"setBlindShield","db":-12.0},
  {"type":"setLaunchNotice","enabled":true},
  {"type":"setStartWithWindows","enabled":true},
  {"type":"setAdjustment","game":"steam:304390","db":-1.5},
  {"type":"remeasure","game":"steam:304390"},
  {"type":"ignore","game":"steam:304390"},
  {"type":"protect","game":"steam:304390"},
  {"type":"notAGame","game":"steam:304390"},
  {"type":"isAGame","game":"steam:304390"},
];
