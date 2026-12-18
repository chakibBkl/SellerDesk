import type { ProductPhoto } from "../../types/api";

export type ProductPhotoLoader = (productId: number) => Promise<ProductPhoto | null>;

export function createProductPhotoObjectUrl(photo: ProductPhoto | null): string | null {
  if (!photo || photo.data.length === 0) return null;
  if (!["image/png", "image/jpeg", "image/webp"].includes(photo.mimeType)) return null;
  return URL.createObjectURL(
    new Blob([new Uint8Array(photo.data)], { type: photo.mimeType }),
  );
}
