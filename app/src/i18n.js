import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import de from "./locales/de.json";
import en from "./locales/en.json";

const saved = typeof localStorage !== "undefined" ? localStorage.getItem("themeloom.lang") : null;

i18n.use(initReactI18next).init({
  resources: { de: { translation: de }, en: { translation: en } },
  lng: saved || "de",
  fallbackLng: "de",
  interpolation: { escapeValue: false },
  returnObjects: true,
});

export function setLanguage(lng) {
  localStorage.setItem("themeloom.lang", lng);
  i18n.changeLanguage(lng);
  document.documentElement.lang = lng;
}

export default i18n;
