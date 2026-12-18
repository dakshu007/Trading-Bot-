import { Suspense } from "react";
import { Studio } from "@/components/studio/Studio";
import { LoadingBlock } from "@/components/app/States";

export const metadata = { title: "Strategy Studio" };

export default function StudioPage() {
  return (
    <Suspense fallback={<LoadingBlock label="Loading studio…" />}>
      <Studio />
    </Suspense>
  );
}
