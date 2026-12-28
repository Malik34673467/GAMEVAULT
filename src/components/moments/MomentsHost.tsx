import { useEffect } from "react";
import { onEvent } from "../../lib/api";
import { useDialogs } from "../../stores/dialogs";
import { useLibrary } from "../../stores/library";
import { checkMilestones, useMoments } from "../../stores/moments";
import { useSettings } from "../../stores/settings";
import { useTracking } from "../../stores/tracking";
import { checkUnpack, useUnpack } from "../../stores/unpack";
import { useUpdate } from "../../stores/update";
import { useYear } from "../../stores/year";
import { LaunchOverlay } from "./LaunchOverlay";
import { MilestoneParty } from "./MilestoneParty";
import { PackOpening } from "./PackOpening";
import { SessionCredits, useWatched } from "./SessionCredits";

/** Start animation, credits and milestones – one after the other, never on top of each other. */
export function MomentsHost({ quiet }: { quiet: boolean }) {
  const version = useLibrary((s) => s.version);
  const wanted = useSettings((s) => s.values.milestones);
  useEffect(() => checkMilestones(), [version, wanted]);
  const unpack = useSettings((s) => s.values.unpackGames);
  useEffect(() => checkUnpack(), [version, unpack, quiet]);
  useEffect(() => {
    const stop = onEvent("gv://achievements-changed", () => checkMilestones());
    return () => void stop.then((f) => f());
  }, []);
  return (
    <>
      <SessionCredits />
      <LaunchOverlay />
      <Party quiet={quiet} />
    </>
  );
}

function Party({ quiet }: { quiet: boolean }) {
  const next = useMoments((s) => s.milestones[0]);
  const busy = useMoments((s) => s.launch != null || s.credits != null);
  const playing = useTracking((s) => Object.keys(s.running).length > 0);
  const updating = useUpdate((s) => s.installing);
  const year = useYear((s) => s.year != null);
  const dialog = useDialogs((s) => s.dialog != null);
  const pack = useUnpack((s) => s.pack);
  const opened = useUnpack((s) => s.opened);
  const watched = useWatched();
  if (updating) return null;
  const free = !busy && !playing && !year && !quiet;
  // An opened pack stays, whatever happens around it.
  if (pack && (opened || (free && !next && !dialog && watched))) return <PackOpening key={pack.upTo} pack={pack} />;
  if (!next || !free) return null;
  return <WhenWatched key={`${next.game.id}:${next.kind}`}>{<MilestoneParty milestone={next} />}</WhenWatched>;
}

function WhenWatched({ children }: { children: React.ReactNode }) {
  return useWatched() ? children : null;
}
