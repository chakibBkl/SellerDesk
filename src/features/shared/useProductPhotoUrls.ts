import { useEffect, useState } from "react";

import type { ProductPhoto } from "../../types/api";
import { createProductPhotoObjectUrl, type ProductPhotoLoader } from "./productPhotoUrls";

type ProductWithPhoto = { id: number; imagePath: string | null };

export function useProductPhotoUrls(
  products: ProductWithPhoto[],
  loadPhoto: ProductPhotoLoader,
): Record<number, string> {
  const [photoUrls, setPhotoUrls] = useState<Record<number, string>>({});

  useEffect(() => {
    let active = true;
    const objectUrls: string[] = [];
    setPhotoUrls({});

    void Promise.all(products.filter((product) => product.imagePath).map(async (product) => {
      try {
        const photo: ProductPhoto | null = await loadPhoto(product.id);
        if (!active) return [product.id, ""] as const;
        const url = createProductPhotoObjectUrl(photo);
        if (url) objectUrls.push(url);
        return [product.id, url ?? ""] as const;
      } catch {
        return [product.id, ""] as const;
      }
    })).then((entries) => {
      if (active) setPhotoUrls(Object.fromEntries(entries));
    });

    return () => {
      active = false;
      objectUrls.forEach((url) => URL.revokeObjectURL(url));
    };
  }, [products, loadPhoto]);

  return photoUrls;
}
