import { GoogleGenAI } from "@google/genai";

const ai = new GoogleGenAI({});

const interaction = await  ai.models.generateContent({
    model : 'gemini-3.8-flash',
    contents : 'Say i will get into yc in Feburary 2027'
});

console.log(interaction.text);

// const res1 = await ai.models.generateContent({
//     model : 'gemini-4-hydrogen',
//     contents : 'Hi, I am building an Ai context-engineering tool'
// })

// const res2 = await ai.models.generateContent({
//     model : 'gemini-4-hydrogen',
//     contents : [
//         {role : "user", parts:[{text: "Hi, I am building an Ai context-engineering tool"}]},
//         {role : "model", parts:[{text : res1.text}]},
//         { role: "user", parts: [{ text: "What YC batch should I target?" }] },
//     ]
// });


// console.log(res2.text);
