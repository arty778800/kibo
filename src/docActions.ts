// What the document tray's buttons do. Output cards are real files in Sidekix's documents folder
// (written by files.rs), so Open, Copy, Save to folder and Reveal all work on that file.

import { invoke } from "@tauri-apps/api/core";
import { open as pickFolder } from "@tauri-apps/plugin-dialog";
import { toast } from "@/components/liquid-glass/glass-toast";
import { errorText } from "./api";
import { copyText } from "./CodeBlock";
import type { TrayItem } from "./trayTypes";

export interface SavedDoc {
  name: string;
  path: string;
  size: number;
}

/** Write a document into this chat's folder. The name is made safe and unique on the Rust side. */
export function saveDocument(tab: string, name: string, content: string): Promise<SavedDoc> {
  return invoke<SavedDoc>("save_document", { tab, name, content });
}

/** The saved file's text (for a preview or Copy). */
export function readDoc(path: string): Promise<string> {
  return invoke<string>("doc_read", { path });
}

export async function openDoc(item: TrayItem) {
  if (!item.path) return;
  try {
    await invoke("doc_open", { path: item.path });
  } catch (err) {
    toast(errorText(err));
  }
}

export async function copyDoc(item: TrayItem) {
  if (!item.path) return;
  try {
    const ok = await copyText(await readDoc(item.path));
    toast(ok ? `Copied ${item.name}` : "Couldn't copy to the clipboard");
  } catch (err) {
    toast(errorText(err));
  }
}

export async function saveDocTo(item: TrayItem) {
  if (!item.path) return;
  try {
    const folder = await pickFolder({ directory: true, multiple: false });
    if (typeof folder !== "string") return;
    await invoke<string>("doc_save_to", { path: item.path, folder });
    toast(`Saved a copy of ${item.name} to ${folder}`);
  } catch (err) {
    toast(errorText(err));
  }
}

export async function revealDoc(item: TrayItem) {
  if (!item.path) return;
  try {
    await invoke("doc_reveal", { path: item.path });
  } catch (err) {
    toast(errorText(err));
  }
}
