import { StrategyLineage } from "@/components/studio/StrategyLineage";

export const metadata = { title: "Strategy lineage" };

export default async function StrategyPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <StrategyLineage id={id} />;
}
