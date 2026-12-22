import type { Metadata } from "next";
import { ButtonLink, PageHeader } from "@/components/ui";
import { VaultGrid } from "@/components/VaultList";

export const metadata: Metadata = { title: "Vaults" };

export default function VaultsPage() {
  return (
    <>
      <div className="flex flex-wrap items-start justify-between gap-4">
        <PageHeader title="Vaults">Every vault created through the VaultKit factory on testnet, newest first, read straight from the chain.</PageHeader>
        <ButtonLink href="/create">Create a vault</ButtonLink>
      </div>
      <VaultGrid />
    </>
  );
}
