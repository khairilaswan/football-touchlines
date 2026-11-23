import { invoke } from "@tauri-apps/api/core";
import type { BoardAction, BoardResult, BoardView } from "./types";

export const boardApi = {
  view: () => invoke<BoardView>("board_view"),
  act: (action: BoardAction) => invoke<BoardResult>("board_action", { action }),
};
