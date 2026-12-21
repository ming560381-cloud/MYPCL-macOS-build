import type { MyPclApi } from '@shared/types';

declare global {
  interface Window {
    mypcl: MyPclApi;
  }
}

export {};
