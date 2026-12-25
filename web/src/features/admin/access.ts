import { useMapEditorAllowed } from "../map-editor/access";

/** Whether the admin panel is offered (ADR 0194): to admins, and to anyone
 * on the local authoring server, as the map editor inside it is. Nothing in
 * it reaches the game server but the map storage, whose door checks every
 * request. */
export const useAdminPanelAllowed = useMapEditorAllowed;
