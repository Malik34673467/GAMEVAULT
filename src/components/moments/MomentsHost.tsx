import { useEffect } from "react";
import { onEvent } from "../../lib/api";
import { useLibrary } from "../../stores/library";
import { checkMilestones, useMoments } from "../../stores/moments";
import { useSettings } from "../../stores/settings";
import { useTracking } from "../../stores/tracking";
import { useUpdate } from "../../stores/update";
import { useYear } from "../../stores/year";
import { LaunchOverlay } from "./LaunchOverlay";
import { MilestoneParty } from "./MilestoneParty";
import { SessionCredits, useWatched } from "./SessionCredits";

/** Start animation, credits and milestones – one after the other, never on top of each other. */
export function MomentsHost({ quiet }: { quiet: boolean }) {
  const version = useLibrary((s) => s.version);
  const wanted = useSettings((s) => s.values.milestones);
  useEffect(() => checkMilestones(), [version, wanted]);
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
  if (!next || busy || playing || updating || year || quiet) return null;
  return <WhenWatched key={`${next.game.id}:${next.kind}`}>{<MilestoneParty milestone={next} />}</WhenWatched>;
}

function WhenWatched({ children }: { children: React.ReactNode }) {
  return useWatched() ? children : null;
}
